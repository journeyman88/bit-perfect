// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The forms that store an image exactly, and the conversion of the pixels.

use bit_perfect_core::primitives::parallel;
use bit_perfect_core::{ChannelLayout, EncodeError, ImageView, PayloadColor, Samples};

use crate::analysis::Analysis;
use crate::chunk::colors_size;
use crate::color::index_bits;
use crate::filter::Rows;
use crate::pixel::{Sample, groups, rgba, with_pixels};

/// The color types that the ICC profile of a file allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allowed {
    Any,
    /// Gray, with or without alpha.
    Gray,
    /// The others, palettes included.
    Color,
}

/// The order of the colors in a palette chosen by the encoder. The colors that
/// are not opaque always come first, so that `tRNS` is short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    FirstSeen,
    Brightness,
}

/// A way to store an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub color: PayloadColor,
    pub depth: u8,
    /// Only with a palette: the index of each color of the set from the
    /// analysis.
    pub indices: Vec<u8>,
}

impl Form {
    /// A form without a palette.
    pub fn direct(color: PayloadColor, depth: u8) -> Self {
        Self {
            color,
            depth,
            indices: Vec::new(),
        }
    }

    /// Bits for each pixel.
    fn pixel_bits(&self) -> u32 {
        channels(&self.color) * u32::from(self.depth)
    }
}

fn channels(color: &PayloadColor) -> u32 {
    match color {
        PayloadColor::Gray { .. } | PayloadColor::Indexed { .. } => 1,
        PayloadColor::GrayAlpha => 2,
        PayloadColor::Rgb { .. } => 3,
        PayloadColor::Rgba => 4,
    }
}

/// The forms that store exactly an image with this analysis: the smallest
/// without a palette, and a palette in each of `orders`. They start from the
/// one that looks smallest for an image of `pixels`: as if compression halved
/// the pixels, but not the colors. On a tie, the palettes are last.
///
/// Empty only if a gray type is required and the image has colors.
pub fn exact_forms(
    analysis: &Analysis,
    allowed: Allowed,
    orders: &[Order],
    pixels: u64,
) -> Vec<Form> {
    let mut forms: Vec<Form> = direct(analysis, allowed).into_iter().collect();
    if let Some(colors) = &analysis.colors
        && allowed != Allowed::Gray
    {
        forms.extend(orders.iter().map(|&order| indexed(colors.colors(), order)));
    }
    // Stable: a tie keeps the order above. Samples in memory are fewer than
    // 2^64, so their bits fit in 128 bits.
    forms.sort_by_key(|form| {
        let bits = u128::from(pixels) * u128::from(form.pixel_bits());
        bits / 16 + u128::from(colors_size(&form.color))
    });
    forms
}

fn direct(analysis: &Analysis, allowed: Allowed) -> Option<Form> {
    let gray = analysis.gray && allowed != Allowed::Color;
    if !gray && allowed == Allowed::Gray {
        return None;
    }
    let depth = if analysis.wide {
        16
    } else if gray && analysis.opaque {
        // Not with a transparent level: common decoders, such as Pillow and
        // LodePNG, ignore it below 8 bits. A palette with the same bits does
        // not have this problem.
        analysis.gray_bits
    } else {
        8
    };
    // The key is in 16 bits: the high ones are the same level in fewer bits.
    let key = analysis.key.map(|key| key.map(|v| v >> (16 - depth)));
    let has_alpha = !analysis.opaque && key.is_none();
    let color = match (gray, has_alpha) {
        (true, true) => PayloadColor::GrayAlpha,
        (true, false) => PayloadColor::Gray {
            transparent: key.map(|[level, ..]| level),
        },
        (false, true) => PayloadColor::Rgba,
        (false, false) => PayloadColor::Rgb { transparent: key },
    };
    Some(Form::direct(color, depth))
}

fn indexed(colors: &[[u8; 4]], order: Order) -> Form {
    let mut positions: Vec<(u8, [u8; 4])> = (0_u8..=u8::MAX).zip(colors.iter().copied()).collect();
    // The positions make every key distinct.
    positions.sort_unstable_by_key(|&(position, [r, g, b, a])| {
        let brightness = match order {
            Order::FirstSeen => 0,
            Order::Brightness => 299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b),
        };
        (a == u8::MAX, brightness, position)
    });
    let mut indices = vec![0_u8; colors.len()];
    for (index, &(position, _)) in (0_u8..=u8::MAX).zip(&positions) {
        indices[usize::from(position)] = index;
    }
    Form {
        depth: index_bits(colors.len()),
        color: PayloadColor::Indexed {
            palette: positions.into_iter().map(|(_, color)| color).collect(),
        },
        indices,
    }
}

/// The position of the color of every pixel in the set from the analysis.
pub fn positions(image: ImageView<'_>, analysis: &Analysis, single_thread: bool) -> Vec<u8> {
    with_pixels!(image, positions_of(analysis, single_thread))
}

fn positions_of<T: Sample, const C: usize>(
    pixels: &[[T; C]],
    analysis: &Analysis,
    single_thread: bool,
) -> Vec<u8> {
    let Some(colors) = &analysis.colors else {
        return Vec::new();
    };
    let parts = parallel::map(&groups(pixels.len(), 1), single_thread, |group| {
        let mut last: Option<([T; C], u8)> = None;
        pixels[group.clone()]
            .iter()
            .map(|pixel| match last {
                Some((color, position)) if color == *pixel => position,
                _ => {
                    let position = colors.position(rgba(pixel).map(Sample::high));
                    last = Some((*pixel, position));
                    position
                }
            })
            .collect::<Vec<u8>>()
    });
    parts.concat()
}

/// The rows of `image` in a form without a palette, which must store it
/// exactly.
///
/// # Errors
///
/// [`EncodeError::OutputTooLarge`] if they do not fit in memory.
pub fn direct_rows(
    image: ImageView<'_>,
    color: &PayloadColor,
    depth: u8,
    single_thread: bool,
) -> Result<Rows, EncodeError> {
    let rows = Rows {
        data: Vec::new(),
        length: row_length(image, channels(color), depth)?,
        pixel: ((channels(color) * u32::from(depth)).div_ceil(8)) as usize,
    };
    let data = with_pixels!(image, convert(color, depth, &rows, image, single_thread));
    Ok(Rows { data, ..rows })
}

/// The rows of an indexed image, from the positions of its colors in another
/// order: `indices` has the index of each position.
///
/// # Errors
///
/// [`EncodeError::OutputTooLarge`] if they do not fit in memory.
pub fn indexed_rows(
    image: ImageView<'_>,
    positions: &[u8],
    indices: &[u8],
    depth: u8,
    single_thread: bool,
) -> Result<Rows, EncodeError> {
    let length = row_length(image, 1, depth)?;
    let data = convert_rows(positions, image, length, single_thread, |row, output| {
        pack(row.iter().map(|&p| indices[usize::from(p)]), depth, output);
    });
    Ok(Rows {
        data,
        length,
        pixel: 1,
    })
}

/// Bytes in a row, if the whole image with its filters can be in memory.
fn row_length(image: ImageView<'_>, channels: u32, depth: u8) -> Result<usize, EncodeError> {
    let bits = u64::from(image.width()) * u64::from(channels * u32::from(depth));
    let length = bits.div_ceil(8);
    (length + 1)
        .checked_mul(u64::from(image.height()))
        .filter(|&total| usize::try_from(total).is_ok())
        .and_then(|_| usize::try_from(length).ok())
        .ok_or(EncodeError::OutputTooLarge)
}

/// Applies `write` to every row of pixels and to its place in the result.
fn convert_rows<P: Sync>(
    pixels: &[P],
    image: ImageView<'_>,
    length: usize,
    single_thread: bool,
    write: impl Fn(&[P], &mut [u8]) + Sync + Send,
) -> Vec<u8> {
    let width = image.width() as usize;
    let height = image.height() as usize;
    let parts = parallel::map(&groups(height, length), single_thread, |group| {
        let mut output = vec![0_u8; group.len() * length];
        let rows = pixels[group.start * width..group.end * width].chunks_exact(width);
        for (row, output) in rows.zip(output.chunks_exact_mut(length)) {
            write(row, output);
        }
        output
    });
    parts.concat()
}

/// Converts a row of pixels to bytes.
type Write<'a, P> = &'a (dyn Fn(&[P], &mut [u8]) + Sync);

fn convert<T: Sample, const C: usize>(
    pixels: &[[T; C]],
    color: &PayloadColor,
    depth: u8,
    rows: &Rows,
    image: ImageView<'_>,
    single_thread: bool,
) -> Vec<u8> {
    let run =
        |write: Write<'_, [T; C]>| convert_rows(pixels, image, rows.length, single_thread, write);
    match (color, depth) {
        (PayloadColor::Gray { .. }, 16) => run(&|row, output| {
            store(row, output, |[r, ..]| r.wide().to_be_bytes());
        }),
        (PayloadColor::Gray { .. } | PayloadColor::Indexed { .. }, _) => run(&|row, output| {
            let level = |pixel: &[T; C]| rgba(pixel)[0].high() >> (8 - depth);
            pack(row.iter().map(level), depth, output);
        }),
        (PayloadColor::GrayAlpha, 16) => run(&|row, output| {
            store(row, output, |[r, _, _, a]| {
                let ([r1, r2], [a1, a2]) = (r.wide().to_be_bytes(), a.wide().to_be_bytes());
                [r1, r2, a1, a2]
            });
        }),
        (PayloadColor::GrayAlpha, _) => run(&|row, output| {
            store(row, output, |[r, _, _, a]| [r.high(), a.high()]);
        }),
        (PayloadColor::Rgb { .. }, 16) => run(&|row, output| {
            store(row, output, |[r, g, b, _]| {
                let [[r1, r2], [g1, g2], [b1, b2]] = [r, g, b].map(|v| v.wide().to_be_bytes());
                [r1, r2, g1, g2, b1, b2]
            });
        }),
        (PayloadColor::Rgb { .. }, _) => run(&|row, output| {
            store(row, output, |[r, g, b, _]| [r.high(), g.high(), b.high()]);
        }),
        (PayloadColor::Rgba, 16) => run(&|row, output| {
            store(row, output, |color| {
                let [[r1, r2], [g1, g2], [b1, b2], [a1, a2]] =
                    color.map(|v| v.wide().to_be_bytes());
                [r1, r2, g1, g2, b1, b2, a1, a2]
            });
        }),
        (PayloadColor::Rgba, _) => run(&|row, output| {
            store(row, output, |color| color.map(Sample::high));
        }),
    }
}

/// Stores every pixel in `N` bytes.
fn store<T: Sample, const C: usize, const N: usize>(
    row: &[[T; C]],
    output: &mut [u8],
    bytes: impl Fn([T; 4]) -> [u8; N],
) {
    for (output, pixel) in output.as_chunks_mut::<N>().0.iter_mut().zip(row) {
        *output = bytes(rgba(pixel));
    }
}

/// Packs values of `depth` bits, from 1 to 8, starting from the high bits of
/// each byte.
fn pack(values: impl Iterator<Item = u8>, depth: u8, output: &mut [u8]) {
    if depth == 8 {
        for (output, value) in output.iter_mut().zip(values) {
            *output = value;
        }
        return;
    }
    let mut output = output.iter_mut();
    let (mut byte, mut free) = (0_u8, 8_u8);
    for value in values {
        free -= depth;
        byte |= value << free;
        if free == 0 {
            if let Some(output) = output.next() {
                *output = byte;
            }
            (byte, free) = (0, 8);
        }
    }
    if free < 8
        && let Some(output) = output.next()
    {
        *output = byte;
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The pixels of the source in the only form the format stores.

use bit_perfect_core::primitives::colors::ColorSet;
use bit_perfect_core::primitives::parallel;
use bit_perfect_core::primitives::pixels::{Sample, groups, rgba, with_pixels};
use bit_perfect_core::{EncodeError, ImageView};

/// A pixel: alpha, red, green and blue from the high byte.
pub type Argb = u32;

pub const OPAQUE: Argb = 0xff00_0000;

/// An image of 8 bits per sample, with what its pixels have in common.
#[derive(Debug, Clone)]
pub struct Source {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Argb>,
    pub opaque: bool,
    /// Red, green and blue are equal in every pixel.
    pub gray: bool,
    /// The distinct colors, if they are at most 256.
    pub colors: Option<ColorSet>,
}

impl Source {
    /// # Errors
    ///
    /// [`EncodeError::UnsupportedBitDepth`] if some sample needs 16 bits.
    pub fn new(image: ImageView<'_>, single_thread: bool) -> Result<Self, EncodeError> {
        with_pixels!(image, convert(image, single_thread))
    }
}

struct Part {
    pixels: Vec<Argb>,
    opaque: bool,
    gray: bool,
    colors: Option<ColorSet>,
}

fn convert<T: Sample, const C: usize>(
    pixels: &[[T; C]],
    image: ImageView<'_>,
    single_thread: bool,
) -> Result<Source, EncodeError> {
    let parts = parallel::map(&groups(pixels.len(), 4), single_thread, |group| {
        convert_part(&pixels[group.clone()])
    });
    let mut source = Source {
        width: image.width(),
        height: image.height(),
        pixels: Vec::with_capacity(pixels.len()),
        opaque: true,
        gray: true,
        colors: Some(ColorSet::new()),
    };
    for part in parts {
        let part = part.ok_or(EncodeError::UnsupportedBitDepth {
            bit_depth: 16,
            max_bit_depth: 8,
        })?;
        source.pixels.extend(part.pixels);
        source.opaque &= part.opaque;
        source.gray &= part.gray;
        source.colors = match (source.colors, part.colors) {
            (Some(mut all), Some(colors)) => all.extend(&colors).then_some(all),
            _ => None,
        };
    }
    Ok(source)
}

/// Nothing if some sample needs 16 bits.
fn convert_part<T: Sample, const C: usize>(pixels: &[[T; C]]) -> Option<Part> {
    let mut part = Part {
        pixels: Vec::with_capacity(pixels.len()),
        opaque: true,
        gray: true,
        colors: Some(ColorSet::new()),
    };
    let mut last: Option<([T; C], Argb)> = None;
    for pixel in pixels {
        // Neighboring pixels are often equal.
        if let Some((color, argb)) = last
            && color == *pixel
        {
            part.pixels.push(argb);
            continue;
        }
        let color = rgba(pixel);
        if !color.iter().all(|v| v.fits_8_bits()) {
            return None;
        }
        let [r, g, b, a] = color.map(Sample::high);
        part.opaque &= a == u8::MAX;
        part.gray &= r == g && g == b;
        if let Some(colors) = &mut part.colors
            && colors.insert([r, g, b, a]).is_none()
        {
            part.colors = None;
        }
        let argb = Argb::from_be_bytes([a, r, g, b]);
        part.pixels.push(argb);
        last = Some((*pixel, argb));
    }
    Some(part)
}

/// Subtracts each channel, modulo 256.
#[inline]
pub fn subtract(a: Argb, b: Argb) -> Argb {
    let high = 0x00ff_00ff | (a & 0xff00_ff00);
    let low = 0xff00_ff00 | (a & 0x00ff_00ff);
    (high.wrapping_sub(b & 0xff00_ff00) & 0xff00_ff00)
        | (low.wrapping_sub(b & 0x00ff_00ff) & 0x00ff_00ff)
}

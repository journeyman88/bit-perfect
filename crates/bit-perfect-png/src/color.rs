// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use bit_perfect_core::{ChannelLayout, EncodeError, ImageView, Palette, PayloadColor, Samples};

use crate::pixel::{Sample, rgba, with_pixels};

/// The form in which the pixels are stored: the color type and the bit depth.
///
/// Every choice is lossless. With one other than [`Auto`](Self::Auto), an
/// image that does not fit exactly is an error, and the header of the file
/// never depends on the pixels.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum PngColor {
    /// The form that gives the smallest file, among those tried.
    ///
    /// It can be any that the PNG specification allows. Some decoders do not
    /// support them all: in gray images with less than 8 bits, Pillow and
    /// LodePNG show the transparent pixels as opaque. Another choice, such as
    /// [`GrayAlpha8`](Self::GrayAlpha8), avoids the problem.
    #[default]
    Auto,
    /// Indices into this palette, with the fewest bits that can index it
    /// whole. An image with a color that is not in the palette gives
    /// [`EncodeError::ColorNotInPalette`].
    Indexed(Palette),
    Gray8,
    GrayAlpha8,
    Rgb8,
    Rgba8,
    Gray16,
    GrayAlpha16,
    Rgb16,
    Rgba16,
}

impl PngColor {
    /// The imposed color type and bit depth, if any.
    pub(crate) fn imposed(&self) -> Option<(PayloadColor, u8)> {
        let gray = PayloadColor::Gray { transparent: None };
        let rgb = PayloadColor::Rgb { transparent: None };
        Some(match self {
            Self::Auto => return None,
            Self::Indexed(palette) => {
                let palette = palette.colors().to_vec();
                let depth = index_bits(palette.len());
                (PayloadColor::Indexed { palette }, depth)
            }
            Self::Gray8 => (gray, 8),
            Self::GrayAlpha8 => (PayloadColor::GrayAlpha, 8),
            Self::Rgb8 => (rgb, 8),
            Self::Rgba8 => (PayloadColor::Rgba, 8),
            Self::Gray16 => (gray, 16),
            Self::GrayAlpha16 => (PayloadColor::GrayAlpha, 16),
            Self::Rgb16 => (rgb, 16),
            Self::Rgba16 => (PayloadColor::Rgba, 16),
        })
    }
}

/// The smallest bit depth whose indices reach `count` colors, at most 256.
pub fn index_bits(count: usize) -> u8 {
    match count {
        0..=2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        _ => 8,
    }
}

/// Checks that an imposed form, other than a palette, stores every pixel.
///
/// # Errors
///
/// [`EncodeError::ColorTypeMismatch`] for the first pixel that it cannot
/// store.
pub fn check_fits(
    image: ImageView<'_>,
    color: &PayloadColor,
    depth: u8,
) -> Result<(), EncodeError> {
    let gray_only = matches!(color, PayloadColor::Gray { .. } | PayloadColor::GrayAlpha);
    let opaque_only = matches!(color, PayloadColor::Gray { .. } | PayloadColor::Rgb { .. });
    with_pixels!(
        image,
        check(image.width(), gray_only, opaque_only, depth < 16)
    )
}

fn check<T: Sample, const C: usize>(
    pixels: &[[T; C]],
    width: u32,
    gray_only: bool,
    opaque_only: bool,
    narrow: bool,
) -> Result<(), EncodeError> {
    let reason = |pixel: &[T; C]| {
        let color = rgba(pixel);
        let [r, g, b, a] = color;
        if gray_only && (r != g || g != b) {
            Some("it is not gray")
        } else if opaque_only && a != T::MAX {
            Some("it is not opaque")
        } else if narrow && !color.iter().all(|v| v.fits_8_bits()) {
            Some("its samples need 16 bits")
        } else {
            None
        }
    };
    let mut rows = pixels.iter();
    // Every row is full, so this ends with the last one.
    let mut y = 0_u32;
    while !rows.as_slice().is_empty() {
        for (x, pixel) in (0..width).zip(&mut rows) {
            if let Some(reason) = reason(pixel) {
                return Err(EncodeError::ColorTypeMismatch { x, y, reason });
            }
        }
        y += 1;
    }
    Ok(())
}

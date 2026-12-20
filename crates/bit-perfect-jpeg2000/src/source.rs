// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What the pixels of the source have in common, and their components.

use bit_perfect_core::primitives::colors::ColorSet;
use bit_perfect_core::primitives::parallel;
use bit_perfect_core::primitives::pixels::{Sample, groups, rgba, with_pixels};
use bit_perfect_core::{ImageView, PayloadColor};

use crate::codestream::Components;

/// The smaller forms in which an image can be stored exactly.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub opaque: bool,
    /// Red, green and blue are equal in every pixel.
    pub gray: bool,
    /// The fewest bits for the color samples and for alpha: 1, 2, 4, 8 or 16.
    /// Below 8 it is meant for gray.
    pub bit_depth: u8,
    /// The distinct colors, if they are at most 256 and fit in 8 bits.
    pub colors: Option<ColorSet>,
}

pub fn analyze(image: ImageView<'_>, single_thread: bool) -> Analysis {
    with_pixels!(image, analyze_pixels(single_thread))
}

fn analyze_pixels<T: Sample, const C: usize>(pixels: &[[T; C]], single_thread: bool) -> Analysis {
    let parts = parallel::map(&groups(pixels.len(), 4), single_thread, |group| {
        analyze_part(&pixels[group.clone()])
    });
    let all = parts.into_iter().reduce(|mut all, part| {
        all.opaque &= part.opaque;
        all.gray &= part.gray;
        all.bit_depth = all.bit_depth.max(part.bit_depth);
        all.colors = match (all.colors, part.colors) {
            (Some(mut colors), Some(others)) => colors.extend(&others).then_some(colors),
            _ => None,
        };
        all
    });
    all.expect("an image has pixels")
}

fn analyze_part<T: Sample, const C: usize>(pixels: &[[T; C]]) -> Analysis {
    let mut part = Analysis {
        opaque: true,
        gray: true,
        bit_depth: 1,
        colors: Some(ColorSet::new()),
    };
    let mut last = None;
    for pixel in pixels {
        // Neighboring pixels are often equal.
        if last == Some(*pixel) {
            continue;
        }
        last = Some(*pixel);
        let color = rgba(pixel);
        let [r, g, b, a] = color;
        part.opaque &= a == T::MAX;
        part.gray &= r == g && g == b;
        for value in color {
            part.bit_depth = part.bit_depth.max(depth(value));
        }
        if part.bit_depth > 8 {
            part.colors = None;
        }
        if let Some(colors) = &mut part.colors
            && colors.insert(color.map(Sample::high)).is_none()
        {
            part.colors = None;
        }
    }
    part
}

/// The fewest bits that give back the sample when they are repeated.
fn depth<T: Sample>(value: T) -> u8 {
    match value.high() {
        _ if !value.fits_8_bits() => 16,
        0 | 255 => 1,
        0x55 | 0xaa => 2,
        high if high.is_multiple_of(17) => 4,
        _ => 8,
    }
}

/// The components of an image in a form that can store it.
pub fn components(
    image: ImageView<'_>,
    color: &PayloadColor,
    bit_depth: u8,
    single_thread: bool,
) -> Components {
    // The positions in red, green, blue and alpha.
    let channels: &[usize] = match color {
        PayloadColor::Gray { .. } => &[0],
        PayloadColor::GrayAlpha => &[0, 3],
        PayloadColor::Rgb { .. } => &[0, 1, 2],
        _ => &[0, 1, 2, 3],
    };
    let planes = parallel::map(channels, single_thread, |&channel| {
        with_pixels!(image, plane(channel, bit_depth))
    });
    Components {
        width: image.width(),
        height: image.height(),
        bit_depth,
        planes,
    }
}

/// One channel, with the level shift: zero is in the middle.
fn plane<T: Sample, const C: usize>(pixels: &[[T; C]], channel: usize, bit_depth: u8) -> Vec<i32> {
    let half = 1_i32 << (bit_depth - 1);
    pixels
        .iter()
        .map(|pixel| {
            let value = rgba(pixel)[channel].wide() >> (16 - bit_depth);
            i32::from(value) - half
        })
        .collect()
}

/// The indices of a palette as the only component.
pub fn indices(image: ImageView<'_>, indices: &[u8], bit_depth: u8) -> Components {
    let half = 1_i32 << (bit_depth - 1);
    Components {
        width: image.width(),
        height: image.height(),
        bit_depth,
        planes: vec![indices.iter().map(|&i| i32::from(i) - half).collect()],
    }
}

/// The bits of an index into a palette.
pub fn index_depth(colors: usize) -> u8 {
    let last = colors.max(2) - 1;
    (last.ilog2() + 1).to_le_bytes()[0]
}

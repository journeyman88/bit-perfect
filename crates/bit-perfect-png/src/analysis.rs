// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What the pixels of an image have in common.

use bit_perfect_core::ImageView;
use bit_perfect_core::primitives::colors::ColorSet;
use bit_perfect_core::primitives::parallel;
use bit_perfect_core::primitives::pixels::{Sample, groups, rgba, with_pixels};

/// What decides which forms store an image exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// Some sample needs 16 bits.
    pub wide: bool,
    /// Red, green and blue are equal in every pixel.
    pub gray: bool,
    /// The fewest bits, from 1 to 8, that store the gray levels. It has
    /// meaning only for a gray image that is not wide.
    pub gray_bits: u8,
    /// Every pixel is opaque.
    pub opaque: bool,
    /// In 16 bits, the only color of the fully transparent pixels, if no
    /// other pixel has it and all the others are opaque.
    pub key: Option<[u16; 3]>,
    /// The distinct colors, if they are at most 256 and the image is not wide.
    pub colors: Option<ColorSet>,
}

impl Analysis {
    pub fn new(image: ImageView<'_>, single_thread: bool) -> Self {
        with_pixels!(image, analyze(single_thread))
    }
}

/// The fully transparent pixels seen so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key<T> {
    None,
    One([T; 3]),
    /// Different colors, or partial transparency somewhere.
    Impossible,
}

struct Partial<T> {
    wide: bool,
    gray: bool,
    gray_bits: u8,
    opaque: bool,
    key: Key<T>,
    colors: Option<ColorSet>,
}

fn analyze<T: Sample, const C: usize>(pixels: &[[T; C]], single_thread: bool) -> Analysis {
    let groups = groups(pixels.len(), 4);
    let parts = parallel::map(&groups, single_thread, |group| {
        analyze_part(&pixels[group.clone()])
    });
    let all = parts
        .into_iter()
        .reduce(merge)
        .expect("an image has at least a pixel");
    let key = match all.key {
        Key::One(key) => {
            let is_free = parallel::map(&groups, single_thread, |group| {
                pixels[group.clone()].iter().all(|pixel| {
                    let [r, g, b, a] = rgba(pixel);
                    a != T::MAX || [r, g, b] != key
                })
            });
            is_free
                .iter()
                .all(|&free| free)
                .then(|| key.map(Sample::wide))
        }
        _ => None,
    };
    Analysis {
        wide: all.wide,
        gray: all.gray,
        gray_bits: all.gray_bits,
        opaque: all.opaque,
        key,
        colors: all.colors.filter(|_| !all.wide),
    }
}

fn analyze_part<T: Sample, const C: usize>(pixels: &[[T; C]]) -> Partial<T> {
    let mut part = Partial {
        wide: false,
        gray: true,
        gray_bits: 1,
        opaque: true,
        key: Key::None,
        colors: Some(ColorSet::new()),
    };
    let mut last = None;
    for pixel in pixels {
        // Neighboring pixels are often equal.
        if last == Some(pixel) {
            continue;
        }
        last = Some(pixel);
        let color = rgba(pixel);
        let [r, g, b, a] = color;
        part.wide |= !color.iter().all(|v| v.fits_8_bits());
        part.gray &= r == g && g == b;
        part.gray_bits = part.gray_bits.max(GRAY_BITS[usize::from(r.high())]);
        if a != T::MAX {
            part.opaque = false;
            part.key = if a == T::ZERO {
                merge_keys(part.key, Key::One([r, g, b]))
            } else {
                Key::Impossible
            };
        }
        if let Some(colors) = &mut part.colors
            && (part.wide || colors.insert(color.map(Sample::high)).is_none())
        {
            part.colors = None;
        }
    }
    part
}

/// `second` comes after `first` in the image: the order of the colors is the
/// one of their first appearance.
fn merge<T: Sample>(first: Partial<T>, second: Partial<T>) -> Partial<T> {
    let colors = match (first.colors, second.colors) {
        (Some(mut colors), Some(others)) => colors.extend(&others).then_some(colors),
        _ => None,
    };
    Partial {
        wide: first.wide || second.wide,
        gray: first.gray && second.gray,
        gray_bits: first.gray_bits.max(second.gray_bits),
        opaque: first.opaque && second.opaque,
        key: merge_keys(first.key, second.key),
        colors,
    }
}

fn merge_keys<T: Eq>(first: Key<T>, second: Key<T>) -> Key<T> {
    match (first, second) {
        (Key::None, key) | (key, Key::None) => key,
        (first, second) if first == second => first,
        _ => Key::Impossible,
    }
}

/// How many bits each 8-bit gray level needs: 1, 2, 4 or 8.
static GRAY_BITS: [u8; 256] = gray_bits();

const fn gray_bits() -> [u8; 256] {
    let mut table = [8_u8; 256];
    let mut level = 0_usize;
    while level < 256 {
        if level.is_multiple_of(255) {
            table[level] = 1;
        } else if level.is_multiple_of(85) {
            table[level] = 2;
        } else if level.is_multiple_of(17) {
            table[level] = 4;
        }
        level += 1;
    }
    table
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What the pixels of an image have in common.

use bit_perfect_core::primitives::parallel;
use bit_perfect_core::{ChannelLayout, ImageView, Samples};

use crate::pixel::{Sample, groups, rgba, with_pixels};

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
        (Some(mut colors), Some(others)) => others
            .colors
            .iter()
            .all(|&color| colors.insert(color).is_some())
            .then_some(colors),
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

const SLOT_BITS: u32 = 10;
const EMPTY: u16 = u16::MAX;

/// At most 256 colors, in the order they were added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorSet {
    colors: Vec<[u8; 4]>,
    /// For each hash, the position of a color. A color whose slot is taken is
    /// in the next free one.
    slots: Vec<u16>,
}

impl ColorSet {
    fn new() -> Self {
        Self {
            colors: Vec::new(),
            slots: vec![EMPTY; 1 << SLOT_BITS],
        }
    }

    pub fn colors(&self) -> &[[u8; 4]] {
        &self.colors
    }

    /// The slot that has `color`, or the free one where it would go. There
    /// are always free slots, because they are four times the colors.
    fn slot(&self, color: [u8; 4]) -> usize {
        let hash = u32::from_le_bytes(color).wrapping_mul(0x9e37_79b1);
        let mut slot = (hash >> (u32::BITS - SLOT_BITS)) as usize;
        loop {
            match self.slots[slot] {
                EMPTY => return slot,
                position if self.colors[usize::from(position)] == color => return slot,
                _ => slot = (slot + 1) % self.slots.len(),
            }
        }
    }

    /// The position of `color`, which is added if it is new. Nothing if the
    /// set is full.
    fn insert(&mut self, color: [u8; 4]) -> Option<u16> {
        let slot = self.slot(color);
        if self.slots[slot] == EMPTY {
            let position = u16::try_from(self.colors.len()).ok().filter(|&p| p < 256)?;
            self.colors.push(color);
            self.slots[slot] = position;
        }
        Some(self.slots[slot])
    }

    /// The position of a color of the set.
    pub fn position(&self, color: [u8; 4]) -> u8 {
        u8::try_from(self.slots[self.slot(color)]).expect("the color is in the set")
    }
}

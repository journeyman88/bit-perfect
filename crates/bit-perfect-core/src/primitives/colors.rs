// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Sets of at most 256 colors, for images that can have a palette.

use crate::ImageView;

use super::parallel;
use super::pixels::{Sample, groups, rgba, with_pixels};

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
    #[must_use]
    pub fn new() -> Self {
        Self {
            colors: Vec::new(),
            slots: vec![EMPTY; 1 << SLOT_BITS],
        }
    }

    #[must_use]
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
    pub fn insert(&mut self, color: [u8; 4]) -> Option<u16> {
        let slot = self.slot(color);
        if self.slots[slot] == EMPTY {
            let position = u16::try_from(self.colors.len()).ok().filter(|&p| p < 256)?;
            self.colors.push(color);
            self.slots[slot] = position;
        }
        Some(self.slots[slot])
    }

    /// The position of a color of the set.
    #[must_use]
    pub fn position(&self, color: [u8; 4]) -> u8 {
        u8::try_from(self.slots[self.slot(color)]).expect("the color is in the set")
    }
    /// Adds the colors of another set, in their order. False if they do not
    /// fit; then this set is of no use.
    pub fn extend(&mut self, others: &Self) -> bool {
        others
            .colors
            .iter()
            .all(|&color| self.insert(color).is_some())
    }

    /// The position in the set of the color of every pixel of `image`, whose
    /// colors must all be in the set and fit in 8 bits.
    #[must_use]
    pub fn positions(&self, image: ImageView<'_>, single_thread: bool) -> Vec<u8> {
        with_pixels!(image, positions(self, single_thread))
    }
}

impl Default for ColorSet {
    fn default() -> Self {
        Self::new()
    }
}

fn positions<T: Sample, const C: usize>(
    pixels: &[[T; C]],
    colors: &ColorSet,
    single_thread: bool,
) -> Vec<u8> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_keep_the_order_of_their_first_appearance() {
        let mut set = ColorSet::new();
        assert_eq!(set.insert([9, 0, 0, 255]), Some(0));
        assert_eq!(set.insert([1, 0, 0, 255]), Some(1));
        assert_eq!(set.insert([9, 0, 0, 255]), Some(0));
        let mut others = ColorSet::new();
        assert!(others.insert([1, 0, 0, 255]).is_some());
        assert!(others.insert([0; 4]).is_some());
        assert!(set.extend(&others));
        assert_eq!(set.colors(), [[9, 0, 0, 255], [1, 0, 0, 255], [0; 4]]);
        assert_eq!(set.position([0; 4]), 2);
    }

    #[test]
    fn the_257th_color_does_not_fit() {
        let mut set = ColorSet::new();
        for i in 0..=u8::MAX {
            assert_eq!(set.insert([i, 0, i, 0]), Some(u16::from(i)));
        }
        assert_eq!(set.insert([0, 1, 0, 0]), None);
        assert_eq!(set.insert([7, 0, 7, 0]), Some(7));
    }
}

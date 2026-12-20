// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Color tables and images of indices.

use bit_perfect_core::primitives::parallel;

use crate::source::{Argb, OPAQUE};

/// How many pixels are joined in one, as a power of 2.
pub fn packing(colors: usize) -> u32 {
    match colors {
        0..=2 => 3,
        3..=4 => 2,
        5..=16 => 1,
        _ => 0,
    }
}

/// The pixels of an image of indices: the index is in green, and small ones
/// are joined. `indices` has the index for each position.
pub fn index_image(
    positions: &[u8],
    indices: &[u8],
    width: usize,
    packing: u32,
    single_thread: bool,
) -> Vec<Argb> {
    let pixel = |index: u32| OPAQUE | index << 8_u32;
    let depth = 8_u32 >> packing;
    let rows: Vec<&[u8]> = positions.chunks_exact(width).collect();
    let parts = parallel::map(
        &rows,
        single_thread || positions.len() < 1 << 16_u32,
        |row| {
            row.chunks(1 << packing)
                .map(|joined| {
                    // The first pixel is in the lowest bits.
                    let value = joined.iter().rev().fold(0_u32, |value, &position| {
                        value << depth | u32::from(indices[usize::from(position)])
                    });
                    pixel(value)
                })
                .collect::<Vec<Argb>>()
        },
    );
    parts.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_pixel_is_in_the_low_bits() {
        let pixels = index_image(&[1, 0, 1, 1, 0, 1], &[0, 1], 3, 3, true);
        assert_eq!(pixels, [OPAQUE | 0b101 << 8_u32, OPAQUE | 0b101 << 8_u32]);
        let pixels = index_image(&[3, 1, 2], &[0, 1, 2, 3], 3, 1, true);
        assert_eq!(pixels, [OPAQUE | 0x13 << 8_u32, OPAQUE | 0x02 << 8_u32]);
    }
}

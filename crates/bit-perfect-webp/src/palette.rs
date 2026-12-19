// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Color tables and images of indices.

use bit_perfect_core::primitives::colors::ColorSet;
use bit_perfect_core::primitives::parallel;

use crate::source::{Argb, OPAQUE};

/// The order of the colors in a table chosen by the encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    FirstSeen,
    Brightness,
    /// Colors that are often side by side in the image have near indices.
    Neighbors,
}

/// How many pixels are joined in one, as a power of 2.
pub fn packing(colors: usize) -> u32 {
    match colors {
        0..=2 => 3,
        3..=4 => 2,
        5..=16 => 1,
        _ => 0,
    }
}

/// The index of each color of the set, in the order given.
pub fn indices(colors: &ColorSet, order: Order, positions: &[u8], width: usize) -> Vec<u8> {
    let count = colors.colors().len();
    let sorted: Vec<usize> = match order {
        Order::FirstSeen => (0..count).collect(),
        Order::Brightness => {
            let mut sorted: Vec<usize> = (0..count).collect();
            // Stable, so that a tie keeps the order.
            sorted.sort_by_key(|&i| {
                let [r, g, b, a] = colors.colors()[i].map(u32::from);
                (a, 299 * r + 587 * g + 114 * b)
            });
            sorted
        }
        Order::Neighbors => by_neighbors(count, positions, width),
    };
    let mut indices = vec![0_u8; count];
    for (index, position) in (0_u8..=u8::MAX).zip(sorted) {
        indices[position] = index;
    }
    indices
}

/// Starts from the most common pair and adds, at one of the two ends, the
/// color that is most often near those at that end.
fn by_neighbors(count: usize, positions: &[u8], width: usize) -> Vec<usize> {
    if count < 3 {
        return (0..count).collect();
    }
    let mut pairs = vec![0_u32; count * count];
    let mut add = |a: u8, b: u8| {
        if a != b {
            pairs[usize::from(a) * count + usize::from(b)] += 1;
            pairs[usize::from(b) * count + usize::from(a)] += 1;
        }
    };
    for row in positions.chunks_exact(width) {
        for pair in row.windows(2) {
            add(pair[0], pair[1]);
        }
    }
    for (&a, &b) in positions.iter().zip(&positions[width..]) {
        add(a, b);
    }
    let common = |a: usize, b: usize| u64::from(pairs[a * count + b]);
    let mut first = (0_usize, 1_usize);
    for a in 0..count {
        for b in a + 1..count {
            if common(a, b) > common(first.0, first.1) {
                first = (a, b);
            }
        }
    }
    let mut line = std::collections::VecDeque::from([first.0, first.1]);
    let mut left: Vec<usize> = (0..count).filter(|i| !line.contains(i)).collect();
    while !left.is_empty() {
        // The nearest to the end count the most.
        let near = |color: usize, end: &mut dyn Iterator<Item = &usize>| -> u64 {
            end.take(8)
                .zip(0_u32..)
                .map(|(&other, i)| common(color, other) << (8 - i))
                .sum()
        };
        let mut best = (0_usize, false, 0_u64);
        for (i, &color) in left.iter().enumerate() {
            let front = near(color, &mut line.iter());
            let back = near(color, &mut line.iter().rev());
            let value = front.max(back);
            if value > best.2 {
                best = (i, front > back, value);
            }
        }
        let color = left.remove(best.0);
        if best.1 {
            line.push_front(color);
        } else {
            line.push_back(color);
        }
    }
    line.into()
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

    fn set(colors: &[[u8; 4]]) -> ColorSet {
        let mut set = ColorSet::new();
        for &color in colors {
            set.insert(color).unwrap();
        }
        set
    }

    #[test]
    fn orders() {
        let gray = |v: u8| [v, v, v, 255];
        let colors = set(&[gray(9), gray(1), gray(5), [200, 200, 200, 0]]);
        let positions = [0, 2, 0, 2, 1, 1, 1, 3];
        let order = |order| indices(&colors, order, &positions, 8);
        assert_eq!(order(Order::FirstSeen), [0, 1, 2, 3]);
        assert_eq!(order(Order::Brightness), [3, 1, 2, 0]);
        // The line is 0, 2, 1, 3.
        assert_eq!(order(Order::Neighbors), [0, 2, 1, 3]);
    }

    #[test]
    fn every_order_uses_each_index_once() {
        for count in [1, 2, 3, 17, 256_usize] {
            let colors: Vec<[u8; 4]> = (0_u8..=255).map(|v| [v ^ 0x5a, 3, v, 255]).collect();
            let colors = set(&colors[..count]);
            let positions: Vec<u8> = (0..600_usize)
                .map(|i| u8::try_from(i * i / 7 % count).unwrap())
                .collect();
            for order in [Order::FirstSeen, Order::Brightness, Order::Neighbors] {
                let mut indices = indices(&colors, order, &positions, 20);
                indices.sort_unstable();
                let all: Vec<u8> = (0_u8..=255).take(count).collect();
                assert_eq!(indices, all, "{order:?}");
            }
        }
    }

    #[test]
    fn the_first_pixel_is_in_the_low_bits() {
        let pixels = index_image(&[1, 0, 1, 1, 0, 1], &[0, 1], 3, 3, true);
        assert_eq!(pixels, [OPAQUE | 0b101 << 8_u32, OPAQUE | 0b101 << 8_u32]);
        let pixels = index_image(&[3, 1, 2], &[0, 1, 2, 3], 3, 1, true);
        assert_eq!(pixels, [OPAQUE | 0x13 << 8_u32, OPAQUE | 0x02 << 8_u32]);
    }
}

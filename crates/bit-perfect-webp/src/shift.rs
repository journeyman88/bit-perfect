// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The color transform: red and blue without what green, and red, say about
//! them.

use bit_perfect_core::primitives::cost;
use bit_perfect_core::primitives::parallel;

use crate::predictor::{row_groups, space};
use crate::source::Argb;

/// What to multiply the other channels by, in units of 1/32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Multipliers {
    pub green_to_red: i8,
    pub green_to_blue: i8,
    pub red_to_blue: i8,
}

impl Multipliers {
    /// As a pixel of the image that describes the transform.
    pub fn pixel(self) -> Argb {
        Argb::from_be_bytes([
            u8::MAX,
            self.red_to_blue.cast_unsigned(),
            self.green_to_blue.cast_unsigned(),
            self.green_to_red.cast_unsigned(),
        ])
    }
}

/// How the multipliers are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coloring {
    /// A block is a square with a side of 2^`bits`.
    pub bits: u32,
    /// The last step of the search.
    pub precision: i8,
}

const FIRST_STEP: i8 = 32;
const BIT: i64 = 1 << cost::LOG2_FRACTION_BITS;

#[inline]
fn delta(multiplier: i8, value: u8) -> u8 {
    let product = i16::from(multiplier) * i16::from(value.cast_signed());
    (product >> 5_u32).to_le_bytes()[0]
}

#[inline]
fn red(multiplier: i8, pixel: Argb) -> u8 {
    let [_, g, r, _] = pixel.to_le_bytes();
    r.wrapping_sub(delta(multiplier, g))
}

#[inline]
fn blue(green_to_blue: i8, red_to_blue: i8, pixel: Argb) -> u8 {
    let [b, g, r, _] = pixel.to_le_bytes();
    b.wrapping_sub(delta(green_to_blue, g))
        .wrapping_sub(delta(red_to_blue, r))
}

#[inline]
fn shifted(multipliers: Multipliers, pixel: Argb) -> Argb {
    let [_, g, _, a] = pixel.to_le_bytes();
    let b = blue(multipliers.green_to_blue, multipliers.red_to_blue, pixel);
    Argb::from_le_bytes([b, g, red(multipliers.green_to_red, pixel), a])
}

/// The space for a multiplier, which is small if it is equal to a neighbor.
fn multiplier_space(value: i8, neighbors: [i8; 2]) -> i64 {
    let different = neighbors.iter().filter(|&&n| n != value).count();
    let different = i64::try_from(different).expect("at most 2");
    3 * BIT * different + if value == 0 { 0 } else { BIT }
}

fn count(block: &[Argb], f: impl Fn(Argb) -> u8) -> [u32; 256] {
    let mut counts = [0_u32; 256];
    for &pixel in block {
        counts[usize::from(f(pixel))] += 1;
    }
    counts
}

/// The multipliers of a block, given the red and the blue before it, and the
/// blocks on the left and above.
fn choose_block(
    block: &[Argb],
    before: &[[u32; 256]; 2],
    neighbors: [Multipliers; 2],
    precision: i8,
) -> Multipliers {
    let red_space = |m: i8| {
        space(&count(block, |p| red(m, p)), &before[0])
            + multiplier_space(m, neighbors.map(|n| n.green_to_red))
    };
    let blue_space = |g: i8, r: i8| {
        space(&count(block, |p| blue(g, r, p)), &before[1])
            + multiplier_space(g, neighbors.map(|n| n.green_to_blue))
            + multiplier_space(r, neighbors.map(|n| n.red_to_blue))
    };
    let mut best = Multipliers::default();
    let mut best_red = red_space(0);
    let mut best_blue = blue_space(0, 0);
    for near in neighbors {
        if near.green_to_red != best.green_to_red {
            let space = red_space(near.green_to_red);
            if space < best_red {
                (best_red, best.green_to_red) = (space, near.green_to_red);
            }
        }
        let pair = (near.green_to_blue, near.red_to_blue);
        if pair != (best.green_to_blue, best.red_to_blue) {
            let space = blue_space(pair.0, pair.1);
            if space < best_blue {
                (best_blue, best.green_to_blue, best.red_to_blue) = (space, pair.0, pair.1);
            }
        }
    }
    let mut step = FIRST_STEP;
    while step >= precision {
        let center = best.green_to_red;
        let moved = [center.checked_sub(step), center.checked_add(step)];
        for m in moved.into_iter().flatten() {
            let space = red_space(m);
            if space < best_red {
                (best_red, best.green_to_red) = (space, m);
            }
        }
        let center = (best.green_to_blue, best.red_to_blue);
        for (dg, dr) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, 1), (1, -1)] {
            let moved = (
                center.0.checked_add(step * dg),
                center.1.checked_add(step * dr),
            );
            if let (Some(g), Some(r)) = moved {
                let space = blue_space(g, r);
                if space < best_blue {
                    (best_blue, best.green_to_blue, best.red_to_blue) = (space, g, r);
                }
            }
        }
        step /= 2;
    }
    best
}

/// The multipliers of each block, in row order.
pub fn choose(
    pixels: &[Argb],
    width: usize,
    coloring: Coloring,
    single_thread: bool,
) -> Vec<Multipliers> {
    let height = pixels.len() / width;
    let side = 1_usize << coloring.bits;
    let (columns, rows) = (width.div_ceil(side), height.div_ceil(side));
    let parts = parallel::map(&row_groups(rows), single_thread, |group| {
        let mut before = [[0_u32; 256]; 2];
        let mut all: Vec<Multipliers> = Vec::with_capacity(group.len() * columns);
        let mut block = Vec::with_capacity(side * side);
        for row in group.clone() {
            for column in 0..columns {
                block.clear();
                let start = column * side;
                for y in row * side..height.min((row + 1) * side) {
                    let line = &pixels[y * width..(y + 1) * width];
                    block.extend_from_slice(&line[start..width.min(start + side)]);
                }
                let place = all.len();
                let left = if column > 0 {
                    all[place - 1]
                } else {
                    Multipliers::default()
                };
                let above = if place >= columns {
                    all[place - columns]
                } else {
                    left
                };
                let best = choose_block(&block, &before, [left, above], coloring.precision);
                for &pixel in &block {
                    let [b, _, r, _] = shifted(best, pixel).to_le_bytes();
                    before[0][usize::from(r)] += 1;
                    before[1][usize::from(b)] += 1;
                }
                all.push(best);
            }
        }
        all
    });
    parts.concat()
}

pub fn apply(
    pixels: &[Argb],
    width: usize,
    bits: u32,
    multipliers: &[Multipliers],
    single_thread: bool,
) -> Vec<Argb> {
    let side = 1_usize << bits;
    let columns = width.div_ceil(side);
    let rows = (pixels.len() / width).div_ceil(side);
    let parts = parallel::map(&row_groups(rows), single_thread, |group| {
        let start = group.start * side * width;
        let end = pixels.len().min(group.end * side * width);
        let mut output = pixels[start..end].to_vec();
        for (y, row) in (group.start * side..).zip(output.chunks_exact_mut(width)) {
            let multipliers = &multipliers[(y >> bits) * columns..];
            for (block, &multipliers) in row.chunks_mut(side).zip(multipliers) {
                for pixel in block {
                    *pixel = shifted(multipliers, *pixel);
                }
            }
        }
        output
    });
    parts.concat()
}

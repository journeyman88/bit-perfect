// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Prediction of each pixel from its neighbors.

use std::ops::Range;

use bit_perfect_core::primitives::cost;
use bit_perfect_core::primitives::parallel;

use crate::source::{Argb, OPAQUE, subtract};

/// How the modes are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prediction {
    /// A block is a square with a side of 2^`bits`.
    pub bits: u32,
    /// The modes to try. On a tie, the first.
    pub modes: &'static [u8],
}

#[inline]
fn average(a: Argb, b: Argb) -> Argb {
    (a & b) + (((a ^ b) & 0xfefe_fefe) >> 1_u32)
}

#[inline]
fn each(a: Argb, b: Argb, c: Argb, f: impl Fn(i32, i32, i32) -> i32) -> Argb {
    let (a, b, c) = (a.to_le_bytes(), b.to_le_bytes(), c.to_le_bytes());
    let mut result = [0_u8; 4];
    for i in 0..4 {
        let value = f(i32::from(a[i]), i32::from(b[i]), i32::from(c[i]));
        result[i] = value.clamp(0_i32, 255_i32).to_le_bytes()[0];
    }
    Argb::from_le_bytes(result)
}

#[inline]
fn difference(a: Argb, b: Argb) -> u32 {
    let (a, b) = (a.to_le_bytes(), b.to_le_bytes());
    let mut sum = 0_u32;
    for i in 0..4 {
        sum += u32::from(a[i].abs_diff(b[i]));
    }
    sum
}

/// The nearest of the two to `left + top - top_left`.
#[inline]
fn select(left: Argb, top: Argb, top_left: Argb) -> Argb {
    if difference(top, top_left) < difference(left, top_left) {
        left
    } else {
        top
    }
}

/// Writes the differences between some pixels of a row, neither the first of
/// the row nor in the first row, and their predictions. The neighbors are the
/// pixel before, and those above from the one before to the one after. After
/// the last pixel of a row comes the first of the next, as the format wants.
fn predict_row(pixels: &[Argb], start: usize, width: usize, mode: u8, output: &mut [Argb]) {
    let count = output.len();
    let current = &pixels[start - 1..start + count];
    let above = &pixels[start - width - 1..=start - width + count];
    /// Monomorphic, so that each mode has a loop of its own.
    #[inline]
    fn apply(
        current: &[Argb],
        above: &[Argb],
        output: &mut [Argb],
        predict: impl Fn(Argb, Argb, Argb, Argb) -> Argb,
    ) {
        let pairs = current.windows(2).zip(above.windows(3));
        for (output, (current, above)) in output.iter_mut().zip(pairs) {
            let prediction = predict(current[0], above[1], above[2], above[0]);
            *output = subtract(current[1], prediction);
        }
    }
    match mode {
        0 => apply(current, above, output, |_, _, _, _| OPAQUE),
        1 => apply(current, above, output, |l, _, _, _| l),
        2 => apply(current, above, output, |_, t, _, _| t),
        3 => apply(current, above, output, |_, _, tr, _| tr),
        4 => apply(current, above, output, |_, _, _, tl| tl),
        5 => apply(current, above, output, |l, t, tr, _| {
            average(average(l, tr), t)
        }),
        6 => apply(current, above, output, |l, _, _, tl| average(l, tl)),
        7 => apply(current, above, output, |l, t, _, _| average(l, t)),
        8 => apply(current, above, output, |_, t, _, tl| average(tl, t)),
        9 => apply(current, above, output, |_, t, tr, _| average(t, tr)),
        10 => apply(current, above, output, |l, t, tr, tl| {
            average(average(l, tl), average(t, tr))
        }),
        11 => apply(current, above, output, |l, t, _, tl| select(l, t, tl)),
        12 => apply(current, above, output, |l, t, _, tl| {
            each(l, t, tl, |l, t, tl| l + t - tl)
        }),
        _ => apply(current, above, output, |l, t, _, tl| {
            each(average(l, t), tl, 0, |a, tl, _| a + (a - tl) / 2_i32)
        }),
    }
}

/// The differences for the pixels of a row from column `x`, with the rules for
/// the borders.
fn residuals(pixels: &[Argb], width: usize, (x, y): (usize, usize), mode: u8, output: &mut [Argb]) {
    let start = y * width + x;
    let mut output = output;
    let mut first = start;
    if y == 0 {
        for (i, output) in (start..).zip(output) {
            let prediction = if i == 0 { OPAQUE } else { pixels[i - 1] };
            *output = subtract(pixels[i], prediction);
        }
        return;
    }
    if x == 0 {
        let (border, rest) = output.split_at_mut(1);
        border[0] = subtract(pixels[start], pixels[start - width]);
        output = rest;
        first += 1;
    }
    if !output.is_empty() {
        predict_row(pixels, first, width, mode, output);
    }
}

/// The symbols of the four channels, and how often each occurs.
type Counts = [[u32; 256]; 4];

const NO_COUNTS: Counts = [[0; 256]; 4];

/// `n` times its logarithm.
#[inline]
fn weight(n: u32) -> i64 {
    if n == 0 {
        0
    } else {
        i64::from(n) * i64::from(cost::log2(n))
    }
}

/// An estimate of the space for the symbols of a block: their entropy alone,
/// as if it had its own codes, and together with those before. What does not
/// depend on the choice is left out.
pub fn space(block: &[u32; 256], before: &[u32; 256]) -> i64 {
    -block
        .iter()
        .zip(before)
        .map(|(&n, &before)| saved(n, before))
        .sum::<i64>()
}

#[inline]
fn saved(n: u32, before: u32) -> i64 {
    if n == 0 {
        0
    } else {
        weight(n) + weight(n + before) - weight(before)
    }
}

/// The sum of [`space`] for the four channels of some pixels. `counts` is all
/// zeros, before and after.
fn pixels_space(pixels: &[Argb], before: &Counts, counts: &mut Counts) -> i64 {
    for value in pixels {
        for (counts, v) in counts.iter_mut().zip(value.to_le_bytes()) {
            counts[usize::from(v)] += 1;
        }
    }
    if pixels.len() >= 256 {
        let total = counts.iter().zip(before).map(|(n, b)| space(n, b)).sum();
        *counts = NO_COUNTS;
        return total;
    }
    // Only the symbols that occur, each once.
    let mut total = 0_i64;
    for value in pixels {
        for ((counts, before), v) in counts.iter_mut().zip(before).zip(value.to_le_bytes()) {
            let n = std::mem::take(&mut counts[usize::from(v)]);
            total -= saved(n, before[usize::from(v)]);
        }
    }
    total
}

const BIT: i64 = 1 << cost::LOG2_FRACTION_BITS;

/// The rows of blocks that are decided together. What comes before has an
/// effect only within them.
pub const GROUP: usize = 4;

pub fn row_groups(rows: usize) -> Vec<Range<usize>> {
    (0..rows)
        .step_by(GROUP)
        .map(|start| start..rows.min(start + GROUP))
        .collect()
}

/// The best mode of each block, in row order.
pub fn choose(
    pixels: &[Argb],
    width: usize,
    prediction: Prediction,
    single_thread: bool,
) -> Vec<u8> {
    let height = pixels.len() / width;
    let side = 1_usize << prediction.bits;
    let (columns, rows) = (width.div_ceil(side), height.div_ceil(side));
    if let [only] = prediction.modes {
        return vec![*only; columns * rows];
    }
    let parts = parallel::map(&row_groups(rows), single_thread, |group| {
        let mut before = NO_COUNTS;
        let mut modes: Vec<u8> = Vec::with_capacity(group.len() * columns);
        let mut counts = NO_COUNTS;
        let (mut block, mut best_block) = (Vec::new(), Vec::new());
        for row in group.clone() {
            for column in 0..columns {
                let mut best: Option<(i64, u8)> = None;
                let place = modes.len();
                let left = (column > 0).then(|| modes[place - 1]);
                let above = (place >= columns).then(|| modes[place - columns]);
                let start = column * side;
                let length = side.min(width - start);
                let lines = row * side..height.min((row + 1) * side);
                block.resize(length * lines.len(), 0);
                for &mode in prediction.modes {
                    for (y, output) in lines.clone().zip(block.chunks_exact_mut(length)) {
                        residuals(pixels, width, (start, y), mode, output);
                    }
                    let mut total = pixels_space(&block, &before, &mut counts);
                    // The mode must be stored too.
                    if left != Some(mode) {
                        total += 2 * BIT;
                    }
                    if above != Some(mode) {
                        total += 2 * BIT;
                    }
                    if best.is_none_or(|(least, _)| total < least) {
                        best = Some((total, mode));
                        best_block.clone_from(&block);
                    }
                }
                modes.push(best.expect("there is a mode").1);
                for value in &best_block {
                    for (before, v) in before.iter_mut().zip(value.to_le_bytes()) {
                        before[usize::from(v)] += 1;
                    }
                }
            }
        }
        modes
    });
    parts.concat()
}

/// The differences between every pixel and its prediction.
pub fn apply(
    pixels: &[Argb],
    width: usize,
    bits: u32,
    modes: &[u8],
    single_thread: bool,
) -> Vec<Argb> {
    let height = pixels.len() / width;
    let side = 1_usize << bits;
    let columns = width.div_ceil(side);
    let parts = parallel::map(&row_groups(height.div_ceil(side)), single_thread, |group| {
        let rows = group.start * side..height.min(group.end * side);
        let mut output = vec![0; rows.len() * width];
        for (y, output) in rows.zip(output.chunks_exact_mut(width)) {
            let modes = &modes[(y >> bits) * columns..];
            for ((x, output), &mode) in (0..).step_by(side).zip(output.chunks_mut(side)).zip(modes)
            {
                residuals(pixels, width, (x, y), mode, output);
            }
        }
        output
    });
    parts.concat()
}

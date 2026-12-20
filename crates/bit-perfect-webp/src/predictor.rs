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

/// The pixels that are computed together where the bytes are separate, so that
/// the compiler can use vectors.
const LANES: usize = 8;
type Bytes = [u8; 4 * LANES];

#[inline]
fn bytes(pixels: &[Argb; LANES]) -> Bytes {
    let mut bytes = [0; 4 * LANES];
    for (bytes, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
        *bytes = pixel.to_le_bytes();
    }
    bytes
}

#[inline]
fn from_bytes(bytes: &Bytes) -> [Argb; LANES] {
    let mut pixels = [0; LANES];
    for (bytes, pixel) in bytes.as_chunks::<4>().0.iter().zip(&mut pixels) {
        *pixel = Argb::from_le_bytes(*bytes);
    }
    pixels
}

/// For each pixel the nearest of left and top to `l + t - tl`.
#[inline]
fn select(l: &[Argb; LANES], t: &[Argb; LANES], tl: &[Argb; LANES]) -> [Argb; LANES] {
    let (lb, tb, tlb) = (bytes(l), bytes(t), bytes(tl));
    let (mut dt, mut dl) = ([0_u8; 4 * LANES], [0_u8; 4 * LANES]);
    for i in 0..4 * LANES {
        dt[i] = tb[i].abs_diff(tlb[i]);
        dl[i] = lb[i].abs_diff(tlb[i]);
    }
    let sum = |d: u32| {
        let pairs = (d & 0x00ff_00ff) + (d >> 8_u32 & 0x00ff_00ff);
        (pairs + (pairs >> 16_u32)) & 0xffff
    };
    let (dt, dl) = (from_bytes(&dt), from_bytes(&dl));
    let mut result = [0; LANES];
    for i in 0..LANES {
        result[i] = if sum(dt[i]) < sum(dl[i]) { l[i] } else { t[i] };
    }
    result
}

/// `l + t - tl`, within the bounds.
#[inline]
fn gradient(l: &[Argb; LANES], t: &[Argb; LANES], tl: &[Argb; LANES]) -> [Argb; LANES] {
    let (l, t, tl) = (bytes(l), bytes(t), bytes(tl));
    let mut result = [0_u8; 4 * LANES];
    for i in 0..4 * LANES {
        let value = i16::from(l[i]) + i16::from(t[i]) - i16::from(tl[i]);
        result[i] = value.clamp(0, 255).to_le_bytes()[0];
    }
    from_bytes(&result)
}

/// The average of left and top, and half of its difference from `tl`.
#[inline]
fn half_gradient(l: &[Argb; LANES], t: &[Argb; LANES], tl: &[Argb; LANES]) -> [Argb; LANES] {
    let mut averages = [0; LANES];
    for i in 0..LANES {
        averages[i] = average(l[i], t[i]);
    }
    let (a, tl) = (bytes(&averages), bytes(tl));
    let mut result = [0_u8; 4 * LANES];
    for i in 0..4 * LANES {
        let a = i16::from(a[i]);
        let value = a + (a - i16::from(tl[i])) / 2;
        result[i] = value.clamp(0, 255).to_le_bytes()[0];
    }
    from_bytes(&result)
}

/// Writes the differences between some pixels of a row, neither the first of
/// the row nor in the first row, and their predictions. The neighbors are the
/// pixel before, and those above from the one before to the one after. After
/// the last pixel of a row comes the first of the next, as the format wants.
fn predict_row(pixels: &[Argb], start: usize, width: usize, mode: u8, output: &mut [Argb]) {
    let count = output.len();
    let current = &pixels[start..start + count];
    let left = &pixels[start - 1..][..count];
    let top_left = &pixels[start - width - 1..][..count];
    let top = &pixels[start - width..][..count];
    let top_right = &pixels[start - width + 1..][..count];
    /// Monomorphic, so that each mode has a loop of its own.
    #[inline]
    fn apply(
        current: &[Argb],
        [left, top, top_right, top_left]: [&[Argb]; 4],
        output: &mut [Argb],
        predict: impl Fn(Argb, Argb, Argb, Argb) -> Argb,
    ) {
        let above = top.iter().zip(top_right).zip(top_left);
        for (((output, &pixel), &l), ((&t, &tr), &tl)) in
            output.iter_mut().zip(current).zip(left).zip(above)
        {
            *output = subtract(pixel, predict(l, t, tr, tl));
        }
    }
    /// The same for the modes that need left, top and top left, in groups.
    #[inline]
    fn apply_all(
        current: &[Argb],
        [left, top, _, top_left]: [&[Argb]; 4],
        output: &mut [Argb],
        predict: impl Fn(&[Argb; LANES], &[Argb; LANES], &[Argb; LANES]) -> [Argb; LANES],
    ) {
        let (outputs, last_output) = output.as_chunks_mut::<LANES>();
        let (currents, last_current) = current.as_chunks::<LANES>();
        let (lefts, last_left) = left.as_chunks::<LANES>();
        let (tops, last_top) = top.as_chunks::<LANES>();
        let (top_lefts, last_top_left) = top_left.as_chunks::<LANES>();
        for ((((output, current), l), t), tl) in outputs
            .iter_mut()
            .zip(currents)
            .zip(lefts)
            .zip(tops)
            .zip(top_lefts)
        {
            let predicted = predict(l, t, tl);
            for i in 0..LANES {
                output[i] = subtract(current[i], predicted[i]);
            }
        }
        if !last_output.is_empty() {
            let fill = |last: &[Argb]| {
                let mut all = [0; LANES];
                all[..last.len()].copy_from_slice(last);
                all
            };
            let predicted = predict(&fill(last_left), &fill(last_top), &fill(last_top_left));
            for ((output, &pixel), p) in last_output.iter_mut().zip(last_current).zip(predicted) {
                *output = subtract(pixel, p);
            }
        }
    }
    let near = [left, top, top_right, top_left];
    match mode {
        0 => apply(current, near, output, |_, _, _, _| OPAQUE),
        1 => apply(current, near, output, |l, _, _, _| l),
        2 => apply(current, near, output, |_, t, _, _| t),
        3 => apply(current, near, output, |_, _, tr, _| tr),
        4 => apply(current, near, output, |_, _, _, tl| tl),
        5 => apply(current, near, output, |l, t, tr, _| {
            average(average(l, tr), t)
        }),
        6 => apply(current, near, output, |l, _, _, tl| average(l, tl)),
        7 => apply(current, near, output, |l, t, _, _| average(l, t)),
        8 => apply(current, near, output, |_, t, _, tl| average(tl, t)),
        9 => apply(current, near, output, |_, t, tr, _| average(t, tr)),
        10 => apply(current, near, output, |l, t, tr, tl| {
            average(average(l, tl), average(t, tr))
        }),
        11 => apply_all(current, near, output, select),
        12 => apply_all(current, near, output, gradient),
        _ => apply_all(current, near, output, half_gradient),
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

/// The sum of [`space`] for some channels of some pixels, those whose bit is 1
/// in `CHANNELS`. `counts` is all zeros, before and after.
fn pixels_space<const CHANNELS: usize>(
    pixels: &[Argb],
    before: &Counts,
    counts: &mut Counts,
) -> i64 {
    for value in pixels {
        for (c, (counts, v)) in counts.iter_mut().zip(value.to_le_bytes()).enumerate() {
            if CHANNELS >> c & 1 == 1 {
                counts[usize::from(v)] += 1;
            }
        }
    }
    let mut total = 0_i64;
    if pixels.len() >= 256 {
        for (c, (counts, before)) in counts.iter_mut().zip(before).enumerate() {
            if CHANNELS >> c & 1 == 1 {
                total += space(counts, before);
                counts.fill(0);
            }
        }
        return total;
    }
    // Only the symbols that occur, each once.
    for value in pixels {
        let channels = counts.iter_mut().zip(before).zip(value.to_le_bytes());
        for (c, ((counts, before), v)) in channels.enumerate() {
            if CHANNELS >> c & 1 == 1 {
                let n = std::mem::take(&mut counts[usize::from(v)]);
                total -= saved(n, before[usize::from(v)]);
            }
        }
    }
    total
}

/// [`pixels_space`] for the channels that matter. If alpha is always 255, or red
/// and blue are always 0, they are predicted exactly by every mode, so they do
/// not change the choice.
fn space_of(pixels: &[Argb]) -> fn(&[Argb], &Counts, &mut Counts) -> i64 {
    let changes = pixels.iter().fold(0, |all, &pixel| all | (pixel ^ OPAQUE));
    match changes.to_le_bytes().map(|channel| channel > 0) {
        [false, _, false, false] => pixels_space::<0b0010>,
        [_, _, _, false] => pixels_space::<0b0111>,
        _ => pixels_space::<0b1111>,
    }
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
    let space_of = space_of(pixels);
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
                    let mut total = space_of(&block, &before, &mut counts);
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

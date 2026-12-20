// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The coding of a block of coefficients, bit plane by bit plane (annex D).
//!
//! The samples are visited in stripes of four rows, one column at a time. A
//! word for each column of four has what the contexts need, so that a column
//! without anything to code is skipped at once:
//!
//! - bits 0 to 17: which coefficients are significant, that is already known
//!   to be different from zero, in three columns and six rows: the four
//!   samples and their neighbors. The bit of a column (0 to 2) and a row (0
//!   to 5) is 3 × row + column;
//! - bits 18 to 21: samples coded in the first pass of the plane;
//! - bits 22 to 25: samples refined at least once.

use crate::mq::{MqEncoder, RUN, UNIFORM};

/// Which contexts a band uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// The low frequencies, or the high ones only vertically (LL and LH).
    Low,
    /// The high frequencies only horizontally (HL).
    Horizontal,
    /// The high frequencies in both directions (HH).
    Diagonal,
}

const NEIGHBORS: u32 = (1 << 18) - 1;
const VISITED: u32 = 1 << 18;
const REFINED: u32 = 1 << 22;
/// The four samples themselves.
const OWN: u32 = 1 << 4 | 1 << 7 | 1 << 10 | 1 << 13;
/// In the nine bits around a sample, all but the sample.
const AROUND: u32 = 0x1ef;

/// Table D.1: the context of each combination of neighbors.
const fn zero_contexts(orientation: Orientation) -> [u8; 512] {
    let mut table = [0; 512];
    let mut i = 0_u16;
    while i < 512 {
        let d = (i & 1) + (i >> 2_u32 & 1) + (i >> 6_u32 & 1) + (i >> 8_u32 & 1);
        let v = (i >> 1_u32 & 1) + (i >> 7_u32 & 1);
        let h = (i >> 3_u32 & 1) + (i >> 5_u32 & 1);
        table[i as usize] = match orientation {
            Orientation::Low => straight(h, v, d),
            Orientation::Horizontal => straight(v, h, d),
            Orientation::Diagonal => match (d, h + v) {
                (3.., _) => 8,
                (2, 1..) => 7,
                (2, _) => 6,
                (1, 2..) => 5,
                (1, 1) => 4,
                (1, _) => 3,
                (_, 2..) => 2,
                (_, 1) => 1,
                _ => 0,
            },
        };
        i += 1;
    }
    table
}

const fn straight(h: u16, v: u16, d: u16) -> u8 {
    match (h, v, d) {
        (2, _, _) => 8,
        (1, 1.., _) => 7,
        (1, _, 1..) => 6,
        (1, _, _) => 5,
        (_, 2, _) => 4,
        (_, 1, _) => 3,
        (_, _, 2..) => 2,
        (_, _, 1) => 1,
        _ => 0,
    }
}

/// Tables D.2 and D.3: the context of a sign and if the bit is inverted, for
/// the neighbors above (bits 0 and 1), left (2 and 3), right (4 and 5) and
/// below (6 and 7). Of each, the higher bit tells if it is significant and the
/// lower one if it is negative.
static SIGNS: [(u8, u32); 256] = {
    let mut table = [(0_u8, 0_u32); 256];
    let mut i = 0;
    while i < 256 {
        table[i] = match (sign_of(i, 2) + sign_of(i, 4), sign_of(i, 0) + sign_of(i, 6)) {
            (1.., 1..) => (13, 0),
            (1.., 0_i32) => (12, 0),
            (1.., _) => (11, 0),
            (0_i32, 1..) => (10, 0),
            (0_i32, 0_i32) => (9, 0),
            (0_i32, _) => (10, 1),
            (_, 1..) => (11, 1),
            (_, 0_i32) => (12, 1),
            _ => (13, 1),
        };
        i += 1;
    }
    table
};

/// 1 for a positive neighbor, -1 for a negative one, 0 for one not
/// significant.
const fn sign_of(bits: usize, at: usize) -> i32 {
    match (bits >> (at + 1) & 1, bits >> at & 1) {
        (0, _) => 0,
        (_, 0) => 1,
        _ => -1,
    }
}

/// Sets the bits of a sample in the words of its column and of those around.
#[inline]
fn mark(words: &mut [u32], at: usize, row: usize, stride: usize) {
    words[at] |= 1 << (3 * row + 4);
    words[at - 1] |= 1 << (3 * row + 5);
    words[at + 1] |= 1 << (3 * row + 3);
    if row == 0 {
        let above = at - stride;
        words[above - 1] |= 1 << 17_u32;
        words[above] |= 1 << 16_u32;
        words[above + 1] |= 1 << 15_u32;
    }
    if row == 3 {
        let below = at + stride;
        words[below - 1] |= 1 << 2_u32;
        words[below] |= 1 << 1_u32;
        words[below + 1] |= 1;
    }
}

static LOW: [u8; 512] = zero_contexts(Orientation::Low);
static HORIZONTAL: [u8; 512] = zero_contexts(Orientation::Horizontal);
static DIAGONAL: [u8; 512] = zero_contexts(Orientation::Diagonal);

/// A coded block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    /// Bit planes from the highest that is not empty. 0 if there is none;
    /// then the block has no data.
    pub planes: u8,
    pub data: Vec<u8>,
}

struct Coder {
    /// Columns in a stripe.
    width: usize,
    height: usize,
    /// Words between one stripe and the next: there is a free column at each
    /// side, and a free stripe above and below.
    stride: usize,
    words: Vec<u32>,
    /// For each word, the samples that are negative.
    negative: Vec<u8>,
    /// Like the bits 0 to 17 of the words, for the samples that are
    /// significant and negative.
    signs: Vec<u32>,
    /// Four samples for each column of each stripe.
    magnitudes: Vec<[u32; 4]>,
    contexts: &'static [u8; 512],
    mq: MqEncoder,
}

/// Codes the block that starts at the first item of `data`, whose rows are
/// `stride` apart.
pub fn encode(
    data: &[i32],
    stride: usize,
    (width, height): (usize, usize),
    orientation: Orientation,
) -> Block {
    let stripes = height.div_ceil(4);
    let words = (width + 2) * (stripes + 2);
    let mut coder = Coder {
        width,
        height,
        stride: width + 2,
        words: vec![0; words],
        negative: vec![0; words],
        signs: vec![0; words],
        magnitudes: vec![[0; 4]; width * stripes],
        contexts: match orientation {
            Orientation::Low => &LOW,
            Orientation::Horizontal => &HORIZONTAL,
            Orientation::Diagonal => &DIAGONAL,
        },
        mq: MqEncoder::new(),
    };
    let mut all = 0;
    for (y, row) in data.chunks(stride).take(height).enumerate() {
        let columns = &mut coder.magnitudes[y / 4 * width..][..width];
        let negative = &mut coder.negative[(y / 4 + 1) * (width + 2) + 1..][..width];
        for ((&value, column), negative) in row[..width].iter().zip(columns).zip(negative) {
            let magnitude = value.unsigned_abs();
            all |= magnitude;
            column[y % 4] = magnitude;
            *negative |= u8::from(value < 0_i32) << (y % 4);
        }
    }
    let planes = u32::BITS - all.leading_zeros();
    if planes == 0 {
        return Block::default();
    }
    for plane in (0..planes).rev() {
        if plane + 1 < planes {
            coder.propagate(plane);
            coder.refine(plane);
        }
        coder.clean_up(plane);
    }
    Block {
        planes: planes.to_le_bytes()[0],
        data: coder.mq.finish(),
    }
}

impl Coder {
    /// Calls `f` for every column, with the position of its word, the
    /// magnitudes and the number of rows.
    #[inline]
    fn columns(&mut self, mut f: impl FnMut(&mut Self, usize, [u32; 4], usize)) {
        for stripe in 0..self.height.div_ceil(4) {
            let rows = (self.height - stripe * 4).min(4);
            let first = (stripe + 1) * self.stride + 1;
            for x in 0..self.width {
                let magnitudes = self.magnitudes[stripe * self.width + x];
                f(self, first + x, magnitudes, rows);
            }
        }
    }

    /// Codes the sign of a sample and marks it as significant.
    fn sign(&mut self, at: usize, row: usize) {
        // The four neighbors in line: significant (odd bits), and negative
        // (the even bit below).
        let near = self.words[at] >> (3 * row) & 0xaa;
        let negative_near = self.signs[at] >> (3 * row) & 0xaa;
        let (context, flip) = SIGNS[(near | negative_near >> 1_u32) as usize];
        let negative = self.negative[at] >> row & 1 == 1;
        self.mq.encode(context, u32::from(negative) ^ flip);
        mark(&mut self.words, at, row, self.stride);
        if negative {
            mark(&mut self.signs, at, row, self.stride);
        }
    }

    /// Codes if a sample becomes significant.
    #[inline]
    fn zero(&mut self, at: usize, row: usize, magnitude: u32, plane: u32) {
        let around = self.words[at] >> (3 * row) & 0x1ff;
        let bit = magnitude >> plane & 1;
        self.mq.encode(self.contexts[around as usize], bit);
        if bit == 1 {
            self.sign(at, row);
        }
    }

    /// First pass: the samples near a significant one.
    fn propagate(&mut self, plane: u32) {
        self.columns(|coder, at, magnitudes, rows| {
            // Nothing near, or nothing left to find.
            let word = coder.words[at];
            if word & NEIGHBORS == 0 || word & OWN == OWN {
                return;
            }
            for (row, &magnitude) in magnitudes[..rows].iter().enumerate() {
                let word = coder.words[at] >> (3 * row);
                if word & 1 << 4_u32 == 0 && word & AROUND != 0 {
                    coder.zero(at, row, magnitude, plane);
                    coder.words[at] |= VISITED << row;
                }
            }
        });
    }

    /// Second pass: one more bit of the samples that were significant before
    /// this plane.
    fn refine(&mut self, plane: u32) {
        self.columns(|coder, at, magnitudes, rows| {
            let word = coder.words[at];
            if word & OWN == 0 {
                return;
            }
            for (row, &magnitude) in magnitudes[..rows].iter().enumerate() {
                let near = word >> (3 * row);
                if near & 1 << 4_u32 == 0 || word & VISITED << row != 0 {
                    continue;
                }
                let context = if word & REFINED << row != 0 {
                    16
                } else {
                    14 + u8::from(near & AROUND != 0)
                };
                coder.mq.encode(context, magnitude >> plane & 1);
                coder.words[at] |= REFINED << row;
            }
        });
    }

    /// Third pass: everything else.
    fn clean_up(&mut self, plane: u32) {
        self.columns(|coder, at, magnitudes, rows| {
            // Every sample is already significant.
            if coder.words[at] & OWN == OWN {
                coder.words[at] &= !(15 * VISITED);
                return;
            }
            let mut first = 0;
            if rows == 4 && coder.words[at] & NEIGHBORS == 0 {
                let Some(row) = magnitudes.iter().position(|m| m >> plane & 1 == 1) else {
                    coder.mq.encode(RUN, 0);
                    return;
                };
                coder.mq.encode(RUN, 1);
                coder.mq.encode(UNIFORM, u32::from(row >= 2));
                coder.mq.encode(UNIFORM, u32::from(row % 2 == 1));
                coder.sign(at, row);
                first = row + 1;
            }
            for (row, &magnitude) in magnitudes[..rows].iter().enumerate().skip(first) {
                let word = coder.words[at];
                if word & (1 << (3 * row + 4) | VISITED << row) == 0 {
                    coder.zero(at, row, magnitude, plane);
                }
            }
            coder.words[at] &= !(15 * VISITED);
        });
    }
}

#[cfg(test)]
#[allow(clippy::default_numeric_fallback)]
mod tests {
    use bit_perfect_conformance::j2k::{self, decode_block};

    use super::*;

    fn check(data: &[i32], (width, height): (usize, usize), orientation: Orientation) -> Block {
        let block = encode(data, width, (width, height), orientation);
        let other = match orientation {
            Orientation::Low => j2k::Orientation::Low,
            Orientation::Horizontal => j2k::Orientation::Horizontal,
            Orientation::Diagonal => j2k::Orientation::Diagonal,
        };
        let decoded = decode_block(&block.data, (width, height), other, block.planes.into());
        assert!(decoded == data, "{width}×{height} {orientation:?}");
        block
    }

    #[test]
    fn blocks_survive_a_round_trip() {
        let mut random = 7_u32;
        let mut next = || {
            random = random.wrapping_mul(0x915f_77f5).wrapping_add(0x3c6e_f35f);
            i32::try_from(random >> 1).unwrap()
        };
        for orientation in [
            Orientation::Low,
            Orientation::Horizontal,
            Orientation::Diagonal,
        ] {
            for size in [
                (1, 1),
                (1, 9),
                (9, 1),
                (2, 3),
                (3, 4),
                (5, 5),
                (4, 1024),
                (1024, 4),
                (16, 17),
                (33, 30),
                (64, 63),
                (64, 64),
            ] {
                let count = size.0 * size.1;
                // Noise, then rarer and rarer values with few bits.
                for (bits, rarity) in [(31, 1), (18, 2), (8, 3), (3, 20), (1, 1), (1, 200)] {
                    let data: Vec<i32> = (0..count)
                        .map(|_| {
                            let (value, kept) = (next() >> (31 - bits), next() / 64 % rarity == 0);
                            let sign = if next() & 1 << 20 == 0 { 1 } else { -1 };
                            i32::from(kept) * sign * value
                        })
                        .collect();
                    check(&data, size, orientation);
                }
            }
        }
    }

    #[test]
    fn extreme_blocks() {
        let empty = check(&[0; 12], (4, 3), Orientation::Low);
        assert_eq!(empty, Block::default());
        let last = check(&[0, 0, 0, 0, 0, -1], (3, 2), Orientation::Low);
        assert_eq!(last.planes, 1);
        let most = check(&[i32::MAX, -i32::MAX], (2, 1), Orientation::Diagonal);
        assert_eq!(most.planes, 31);
        // Something that the coder predicts perfectly.
        check(&[1; 4096], (64, 64), Orientation::Horizontal);
        check(&[-5; 4096], (64, 64), Orientation::Low);
    }

    #[test]
    fn only_the_block_is_read() {
        // 5 is outside of the 2×2 block.
        let data = [1, 2, 5, 3, 4, 5];
        let block = encode(&data, 3, (2, 2), Orientation::Low);
        assert_eq!(block, encode(&[1, 2, 3, 4], 2, (2, 2), Orientation::Low));
    }
}

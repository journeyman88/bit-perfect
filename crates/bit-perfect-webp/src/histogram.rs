// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! How often each symbol occurs, and how much space they would take.

use bit_perfect_core::primitives::cost::{self, LOG2_FRACTION_BITS};

use crate::token::{DISTANCE_SYMBOLS, LENGTH_SYMBOLS, Token, prefixed};

const ONE_BIT: u64 = 1 << LOG2_FRACTION_BITS;

/// The symbols of the five codes of a group, one after the other: green with
/// lengths and cached colors, red, blue, alpha, and distances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alphabets {
    cache: usize,
}

impl Alphabets {
    pub fn new(cache_bits: u32) -> Self {
        Self {
            cache: if cache_bits == 0 { 0 } else { 1 << cache_bits },
        }
    }

    pub const fn red(self) -> usize {
        256 + LENGTH_SYMBOLS + self.cache
    }

    pub const fn blue(self) -> usize {
        self.red() + 256
    }

    pub const fn alpha(self) -> usize {
        self.blue() + 256
    }

    pub const fn distance(self) -> usize {
        self.alpha() + 256
    }

    pub const fn len(self) -> usize {
        self.distance() + DISTANCE_SYMBOLS
    }

    /// The five parts, in the order of the stream.
    pub fn split<T>(self, all: &[T]) -> [&[T]; 5] {
        [
            &all[..self.red()],
            &all[self.red()..self.blue()],
            &all[self.blue()..self.alpha()],
            &all[self.alpha()..self.distance()],
            &all[self.distance()..self.len()],
        ]
    }

    /// Calls `f` with each symbol of a token.
    #[inline]
    pub fn symbols(self, token: Token, mut f: impl FnMut(usize)) {
        match token {
            Token::Literal(pixel) => {
                let [a, r, g, b] = pixel.to_be_bytes();
                f(usize::from(g));
                f(self.red() + usize::from(r));
                f(self.blue() + usize::from(b));
                f(self.alpha() + usize::from(a));
            }
            Token::Cached(slot) => f(256 + LENGTH_SYMBOLS + usize::from(slot)),
            Token::Copy { length, distance } => {
                f(256 + prefixed(u32::from(length)).symbol);
                f(self.distance() + prefixed(distance).symbol);
            }
        }
    }

    pub fn histogram<'a>(self, tokens: impl IntoIterator<Item = &'a Token>) -> Vec<u32> {
        let mut histogram = vec![0_u32; self.len()];
        for &token in tokens {
            self.symbols(token, |symbol| histogram[symbol] += 1);
        }
        histogram
    }

    /// An estimate of the space for the codes of a group and for the symbols,
    /// without extra bits, with the fractional bits of `cost::log2`.
    pub fn size(self, histogram: &[u32]) -> u64 {
        self.split(histogram).map(size).iter().sum()
    }

    /// The same for two groups joined.
    pub fn joined_size(self, a: &[u32], b: &[u32], buffer: &mut Vec<u32>) -> u64 {
        buffer.clear();
        buffer.extend(a.iter().zip(b).map(|(a, b)| a + b));
        self.size(buffer)
    }
}

/// An estimate of the space for a code and for its symbols.
fn size(frequencies: &[u32]) -> u64 {
    let (mut total, mut max, mut used) = (0_u32, 0_u32, 0_u32);
    for &f in frequencies {
        total += f;
        max = max.max(f);
        used += u32::from(f > 0);
    }
    match used {
        0 => return 4 * ONE_BIT,
        1 => return 11 * ONE_BIT,
        2 => return (19 + u64::from(total)) * ONE_BIT,
        _ => {}
    }
    // The description is about as long as these measures say: they come from
    // how repeated lengths are written.
    let total_log = cost::log2(total);
    let mut header = 36 * ONE_BIT;
    let mut saved = 0_u64;
    let (mut zeros, mut last, mut same) = (0_u32, 0_u32, 0_u32);
    for &f in frequencies {
        if f == 0 {
            zeros += 1;
            continue;
        }
        if zeros > 0 {
            header += zeros_size(zeros);
            zeros = 0;
            same = 0;
        }
        let log = cost::log2(f);
        saved += u64::from(f) * u64::from(log);
        let length = (total_log - log + (1 << (LOG2_FRACTION_BITS - 1))) >> LOG2_FRACTION_BITS;
        if length == last {
            same += 1;
        } else {
            same = 0;
        }
        last = length;
        header += if same >= 3 { ONE_BIT } else { 3 * ONE_BIT };
    }
    let entropy = (u64::from(total) * u64::from(total_log)).saturating_sub(saved);
    // At best one symbol has a bit and the others two.
    let least = (2 * u64::from(total) - u64::from(max)) * ONE_BIT;
    header + entropy.max(least)
}

/// The description of symbols that do not occur.
fn zeros_size(count: u32) -> u64 {
    match count {
        0..=2 => 2 * u64::from(count) * ONE_BIT,
        3..=10 => 6 * ONE_BIT,
        _ => u64::from(count.div_ceil(138)) * 10 * ONE_BIT,
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Costs of the symbols estimated while parsing, from the tokens just chosen.
//!
//! The parsers that decide only once need them to know when a short match
//! costs more than its literals, which changes a lot with the data: noisy
//! bytes are worth more than flat ones, and matches of one length can be so
//! common that they cost almost nothing.

use crate::primitives::cost::{self, LOG2_FRACTION_BITS};

use super::symbols::{
    DISTANCE_SYMBOLS, Histogram, LITLEN_SYMBOLS, MAX_MATCH, MIN_MATCH, Token, distance_extra_bits,
    distance_symbol, length_symbol,
};

/// How many tokens are chosen with the same costs.
const PERIOD: usize = 1024;
/// How many literals the first costs are based on.
const FIRST_LITERALS: u32 = 2048;

const ONE_BIT: u32 = 1 << LOG2_FRACTION_BITS;
const MAX_LITLEN_COST: u32 = 13 * ONE_BIT;
const MAX_DISTANCE_COST: u32 = 12 * ONE_BIT;
/// From this length on, a match always costs less than its literals: at most
/// 13 + 5 bits for the length and 12 + 13 for the distance, while each literal
/// costs at least one.
const ALWAYS_PAYS: u32 = 44;

pub struct RunningCosts {
    /// The last tokens, which count less as they get older.
    histogram: Histogram,
    litlen: [u32; LITLEN_SYMBOLS],
    /// Extra bits included.
    distance: [u32; DISTANCE_SYMBOLS],
    /// How many tokens have been counted.
    counted: usize,
}

impl RunningCosts {
    /// Costs for the beginning of `data`: the frequencies of its bytes, and a
    /// match every eight of them, of any distance and mostly short.
    pub fn new(data: &[u8]) -> Self {
        let mut histogram = Histogram::EMPTY;
        for &byte in data {
            histogram.litlen[usize::from(byte)] += 1;
        }
        let length = u32::try_from(data.len()).expect("a segment").max(1);
        for frequency in &mut histogram.litlen[..256] {
            let scaled = u64::from(*frequency) * u64::from(FIRST_LITERALS) / u64::from(length);
            *frequency = u32::try_from(scaled).expect("at most FIRST_LITERALS");
        }
        let mut left = FIRST_LITERALS / 8;
        for frequency in &mut histogram.litlen[257..] {
            *frequency = left / 3;
            left -= left / 3;
        }
        histogram.distance.fill(FIRST_LITERALS / 8 / 30);
        let mut costs = Self {
            histogram,
            litlen: [0; LITLEN_SYMBOLS],
            distance: [0; DISTANCE_SYMBOLS],
            counted: 0,
        };
        costs.estimate();
        costs
    }

    /// Tells which tokens have been chosen so far. The costs change only when
    /// there are enough new ones.
    #[inline]
    pub fn update(&mut self, tokens: &[Token]) {
        if tokens.len() - self.counted >= PERIOD {
            self.count(&tokens[self.counted..]);
            self.counted = tokens.len();
        }
    }

    fn count(&mut self, tokens: &[Token]) {
        let Histogram { litlen, distance } = &mut self.histogram;
        for frequency in litlen.iter_mut().chain(distance) {
            *frequency /= 2;
        }
        self.histogram.add(&Histogram::of(tokens));
        self.estimate();
    }

    fn estimate(&mut self) {
        self.litlen = symbol_costs(&self.histogram.litlen, MAX_LITLEN_COST);
        self.distance = symbol_costs(&self.histogram.distance, MAX_DISTANCE_COST);
        for (symbol, cost) in self.distance.iter_mut().enumerate() {
            *cost += distance_extra_bits(symbol) * ONE_BIT;
        }
    }

    /// True if a match costs less than the literals it replaces, the first
    /// bytes of `bytes`.
    #[inline]
    pub fn pays_off(&self, bytes: &[u8], (length, distance): (u32, u32)) -> bool {
        debug_assert!((MIN_MATCH..=MAX_MATCH).contains(&length));
        if length >= ALWAYS_PAYS {
            return true;
        }
        let literals: u32 = bytes[..length as usize]
            .iter()
            .map(|&byte| self.litlen[usize::from(byte)])
            .sum();
        let coded = length_symbol(length);
        let length_cost = self.litlen[coded.symbol] + coded.extra_bits * ONE_BIT;
        length_cost + self.distance[distance_symbol(distance).symbol] < literals
    }
}

fn symbol_costs<const N: usize>(frequencies: &[u32; N], max: u32) -> [u32; N] {
    // As if every symbol had occurred a quarter of a time more.
    let weights = frequencies.map(|f| 4 * f + 1);
    let total = cost::log2(weights.iter().sum());
    weights.map(|w| (total - cost::log2(w)).clamp(ONE_BIT, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_matches_pay_off_only_among_expensive_literals() {
        let noise: Vec<u8> = (0..=u8::MAX).cycle().take(4096).collect();
        let flat: Vec<u8> = noise.iter().map(|b| b % 2).collect();
        let (on_noise, on_flat) = (RunningCosts::new(&noise), RunningCosts::new(&flat));
        assert!(on_noise.pays_off(&noise, (3, 1)));
        assert!(!on_flat.pays_off(&flat, (3, 1)));
        assert!(on_flat.pays_off(&flat, (ALWAYS_PAYS, 32767)));
    }

    #[test]
    fn common_matches_become_cheap() {
        // 4 bits for each literal: 12 for three of them.
        let data: Vec<u8> = (0..16).cycle().take(4096).collect();
        let mut costs = RunningCosts::new(&data);
        assert!(!costs.pays_off(&data, (3, 100)));
        let far = vec![Token::new_match(3, 100); PERIOD];
        costs.update(&far[1..]);
        assert!(!costs.pays_off(&data, (3, 100)), "too few tokens to change");
        costs.update(&far);
        assert!(costs.pays_off(&data, (3, 100)));
    }

    /// The shortcut for long matches gives the same answer as the costs.
    #[test]
    fn long_matches_always_pay_off() {
        let cheapest = ALWAYS_PAYS * ONE_BIT;
        let longest = |limit: u32| {
            let extra = (MIN_MATCH..limit).map(|n| length_symbol(n).extra_bits);
            extra.max().unwrap()
        };
        let distance = (0..DISTANCE_SYMBOLS).map(distance_extra_bits).max();
        let extra = (longest(MAX_MATCH) + distance.unwrap()) * ONE_BIT;
        assert!(MAX_LITLEN_COST + MAX_DISTANCE_COST + extra < cheapest);
    }
}

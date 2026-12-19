// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The choice between single pixels and repetitions.

use std::ops::Range;

use bit_perfect_core::primitives::cost::{self, LOG2_FRACTION_BITS};
use bit_perfect_core::primitives::parallel;

use crate::cache::MISS;
use crate::cluster::Areas;
use crate::histogram::Alphabets;
use crate::matcher::{Match, Matches};
use crate::source::Argb;
use crate::token::{DISTANCE_SYMBOLS, LAST_LENGTH, LENGTH_SYMBOLS, Token, extra_bits, prefixed};

/// Fractional bits of the costs of symbols.
const FRACTION_BITS: u32 = 8;
const ONE_BIT: u32 = 1 << FRACTION_BITS;
/// The cost of the symbols that do not occur, at most: the longest code.
const MAX_COST: u32 = 15 * ONE_BIT;
/// How many pixels the shortest path covers at once. The cost of them all, at
/// most 60 bits each, fits in 32 bits.
const RANGE: usize = 1 << 18;

fn symbol_costs(frequencies: &[u32]) -> Vec<u32> {
    let total = frequencies.iter().sum::<u32>().max(1);
    let alone = frequencies.iter().filter(|&&f| f > 0).count() == 1;
    let total = cost::log2(total);
    let costs = frequencies.iter().map(|&f| {
        if f == 0 {
            // As if it occurred half a time.
            let bits = total + (1 << LOG2_FRACTION_BITS);
            return (bits >> (LOG2_FRACTION_BITS - FRACTION_BITS)).clamp(ONE_BIT, MAX_COST);
        }
        if alone {
            return 0;
        }
        let bits = total - cost::log2(f);
        (bits >> (LOG2_FRACTION_BITS - FRACTION_BITS)).clamp(ONE_BIT, MAX_COST)
    });
    costs.collect()
}

/// The costs of the symbols of a group of codes.
struct Costs {
    /// Extra bits are included for the lengths.
    all: Vec<u32>,
    alphabets: Alphabets,
}

impl Costs {
    fn new(histogram: &[u32], alphabets: Alphabets) -> Self {
        let mut all = alphabets.split(histogram).map(symbol_costs).concat();
        for symbol in 0..LENGTH_SYMBOLS {
            all[256 + symbol] += extra_bits(symbol) * ONE_BIT;
        }
        for symbol in 0..DISTANCE_SYMBOLS {
            all[alphabets.distance() + symbol] += extra_bits(symbol) * ONE_BIT;
        }
        Self { all, alphabets }
    }

    #[inline]
    fn literal(&self, pixel: Argb) -> u32 {
        let [a, r, g, b] = pixel.to_be_bytes();
        self.all[usize::from(g)]
            + self.all[self.alphabets.red() + usize::from(r)]
            + self.all[self.alphabets.blue() + usize::from(b)]
            + self.all[self.alphabets.alpha() + usize::from(a)]
    }

    #[inline]
    fn cached(&self, slot: u16) -> u32 {
        self.all[256 + LENGTH_SYMBOLS + usize::from(slot)]
    }

    #[inline]
    fn length(&self, symbol: usize) -> u32 {
        self.all[256 + symbol]
    }

    #[inline]
    fn distance(&self, distance: u32) -> u32 {
        self.all[self.alphabets.distance() + prefixed(distance).symbol]
    }
}

/// The tokens chosen looking at most one pixel ahead. What a repetition saves
/// is estimated as if all the pixels were stored one by one.
pub fn lazy(pixels: &[Argb], matches: &Matches) -> Vec<Token> {
    let alphabets = Alphabets::new(0);
    let mut histogram = vec![0_u32; alphabets.len()];
    for &pixel in pixels {
        alphabets.symbols(Token::Literal(pixel), |symbol| histogram[symbol] += 1);
    }
    let costs = Costs::new(&histogram, alphabets);
    // The cost of all the pixels before each one, modulo 2^32.
    let mut sums = Vec::with_capacity(pixels.len() + 1);
    let mut sum = 0_u32;
    for &pixel in pixels {
        sums.push(sum);
        sum = sum.wrapping_add(costs.literal(pixel));
    }
    sums.push(sum);

    // The bits saved, and the repetition.
    let best_at = |position: usize| {
        let mut best = (0_u32, Match::default());
        for found in matches.at(position) {
            let end = position + usize::from(found.length);
            let literals = sums[end].wrapping_sub(sums[position]);
            let length = prefixed(u32::from(found.length));
            let distance = prefixed(found.distance);
            let symbols = if found.distance <= 120 { 9 } else { 11 };
            let copy = (symbols + length.extra_bits + distance.extra_bits) * ONE_BIT;
            let saved = literals.saturating_sub(copy);
            if saved > best.0 {
                best = (saved, found);
            }
        }
        best
    };

    let mut tokens = Vec::new();
    let mut i = 0_usize;
    let mut current = best_at(0);
    while i < pixels.len() {
        let next = if i + 1 < pixels.len() {
            best_at(i + 1)
        } else {
            (0, Match::default())
        };
        let (saved, found) = current;
        if saved == 0 || next.0 > saved {
            tokens.push(Token::Literal(pixels[i]));
            i += 1;
            current = next;
        } else {
            tokens.push(Token::Copy {
                length: found.length,
                distance: found.distance,
            });
            i += usize::from(found.length);
            if i < pixels.len() {
                current = best_at(i);
            }
        }
    }
    tokens
}

/// What the parser needs to know about an image.
#[derive(Clone, Copy)]
pub struct Image<'a> {
    pub pixels: &'a [Argb],
    pub width: usize,
    pub matches: &'a Matches,
    /// The slot of each pixel in the cache. Empty without a cache.
    pub hits: &'a [u16],
    pub alphabets: Alphabets,
}

/// The cheapest tokens, for the costs that follow from the codes of each area.
pub fn cheapest(image: Image<'_>, areas: &Areas, single_thread: bool) -> Vec<Token> {
    let costs: Vec<Costs> = areas
        .histograms
        .iter()
        .map(|histogram| Costs::new(histogram, image.alphabets))
        .collect();
    let count = image.pixels.len();
    let ranges: Vec<Range<usize>> = (0..count)
        .step_by(RANGE)
        .map(|start| start..(start + RANGE).min(count))
        .collect();
    parallel::map(&ranges, single_thread, |range| {
        cheapest_in(image, areas, &costs, range.clone())
    })
    .concat()
}

fn cheapest_in(
    image: Image<'_>,
    areas: &Areas,
    costs: &[Costs],
    range: Range<usize>,
) -> Vec<Token> {
    // The cost from each position to the end, and the first token from it.
    let mut rest = vec![0_u32; range.len() + 1];
    let mut choice = vec![Token::Cached(0); range.len()];
    let mut end = range.end;
    while end > range.start {
        // The part of a row that is in one area.
        let y = (end - 1) / image.width;
        let x = (end - 1) % image.width;
        let first = x >> areas.bits << areas.bits;
        let start = (y * image.width + first).max(range.start);
        let costs = &costs[areas.group_at(x, y)];
        for i in (start..end).rev() {
            let place = i - range.start;
            let pixel = image.pixels[i];
            let mut best = costs.literal(pixel) + rest[place + 1];
            let mut token = Token::Literal(pixel);
            if let Some(&slot) = image.hits.get(i)
                && slot != MISS
            {
                let total = costs.cached(slot) + rest[place + 1];
                if total <= best {
                    best = total;
                    token = Token::Cached(slot);
                }
            }
            let after = &rest[place..];
            for found in image.matches.at(i) {
                let longest = usize::from(found.length).min(after.len() - 1);
                let distance = costs.distance(found.distance);
                for (symbol, &last) in LAST_LENGTH.iter().enumerate() {
                    // The longest with the same symbol costs the same, and
                    // leaves less to do.
                    let length = last.min(longest);
                    let total = distance + costs.length(symbol) + after[length];
                    if total < best {
                        best = total;
                        token = Token::Copy {
                            length: u16::try_from(length).expect("at most 4096"),
                            distance: found.distance,
                        };
                    }
                    if last >= longest {
                        break;
                    }
                }
            }
            rest[place] = best;
            choice[place] = token;
        }
        end = start;
    }
    let mut tokens = Vec::new();
    let mut i = 0_usize;
    while i < choice.len() {
        tokens.push(choice[i]);
        i += choice[i].span();
    }
    tokens
}

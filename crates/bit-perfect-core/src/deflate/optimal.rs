// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Minimum-cost parsing: the cheapest sequence of literals and matches for
//! given costs of the symbols, which are then estimated again from the result.

use crate::primitives::cost;

use super::block::Plan;
use super::level::{Level, Parser};
use super::matcher::TreeMatcher;
use super::parse;
use super::split::split;
use super::symbols::{
    DISTANCE_SYMBOLS, Histogram, LITLEN_SYMBOLS, MAX_MATCH, MIN_MATCH, Token, distance_extra_bits,
    distance_symbol, length_symbol,
};

/// Fractional bits of the costs of symbols.
const FRACTION_BITS: u32 = 8;
const ONE_BIT: u32 = 1 << FRACTION_BITS;
/// The cost of the symbols that do not occur, at most: the longest code. It
/// also keeps the cost of a whole segment within 32 bits.
const MAX_COST: u32 = 15 * ONE_BIT;

struct Costs {
    literal: [u32; 256],
    /// By length, extra bits included.
    length: [u32; MAX_MATCH as usize + 1],
    /// By symbol, extra bits included.
    distance: [u32; DISTANCE_SYMBOLS],
}

impl Costs {
    fn new(histogram: &Histogram) -> Self {
        let litlen = symbol_costs::<LITLEN_SYMBOLS>(&histogram.litlen);
        let mut distance = symbol_costs::<DISTANCE_SYMBOLS>(&histogram.distance);
        for (symbol, cost) in distance.iter_mut().enumerate() {
            *cost += distance_extra_bits(symbol) * ONE_BIT;
        }
        let mut literal = [0; 256];
        literal.copy_from_slice(&litlen[..256]);
        let mut length = [0; MAX_MATCH as usize + 1];
        for (cost, n) in length.iter_mut().zip(0..).skip(MIN_MATCH as usize) {
            let coded = length_symbol(n);
            *cost = litlen[coded.symbol] + coded.extra_bits * ONE_BIT;
        }
        Self {
            literal,
            length,
            distance,
        }
    }

    /// For a first pass that knows nothing but which bytes occur.
    fn initial(data: &[u8]) -> Self {
        let mut histogram = Histogram::EMPTY;
        for &byte in data {
            histogram.litlen[usize::from(byte)] += 1;
        }
        // As if there were a match for every two literals, of any distance and
        // mostly short. Costs that are too high for short matches would last:
        // what does not occur in a pass looks expensive to the next.
        let count = u32::try_from(data.len()).expect("a segment");
        let mut left = count / 2;
        for frequency in &mut histogram.litlen[257..] {
            *frequency = left / 3 + 1;
            left -= left / 3;
        }
        histogram.distance.fill(count / 30 + 1);
        Self::new(&histogram)
    }
}

fn symbol_costs<const N: usize>(frequencies: &[u32; N]) -> [u32; N] {
    let total = frequencies.iter().sum::<u32>().max(1);
    let total = cost::log2(total);
    frequencies.map(|f| {
        let bits = if f == 0 {
            // As if it occurred half a time.
            total + (1 << cost::LOG2_FRACTION_BITS)
        } else {
            total - cost::log2(f)
        };
        (bits >> (cost::LOG2_FRACTION_BITS - FRACTION_BITS)).clamp(ONE_BIT, MAX_COST)
    })
}

/// A match with the symbol of its distance, which every pass needs.
#[derive(Debug, Clone, Copy)]
struct Found {
    token: Token,
    length: u16,
    distance_symbol: u16,
}

impl Found {
    fn new(token: Token) -> Self {
        let (length, distance) = token.parts();
        let small = |n: usize| u16::try_from(n).expect("at most 258");
        Self {
            token,
            length: small(length as usize),
            distance_symbol: small(distance_symbol(distance).symbol),
        }
    }

    #[inline]
    fn length(self) -> usize {
        usize::from(self.length)
    }

    #[inline]
    fn distance_symbol(self) -> usize {
        usize::from(self.distance_symbol)
    }

    #[inline]
    fn shortened_to(self, length: usize) -> Token {
        self.token.with_length(length)
    }
}

/// The matches at every position of a segment, each longer than the one
/// before.
struct Matches {
    all: Vec<Found>,
    /// Where those of each position end.
    ends: Vec<usize>,
}

impl Matches {
    fn find(data: &[u8], start: usize, level: &Level) -> Self {
        let mut matcher = TreeMatcher::new();
        for position in 0..start {
            matcher.insert_and_find(data, position, level.depth, level.nice, |_| ());
        }
        let mut all = Vec::new();
        let mut ends = Vec::with_capacity(data.len() - start);
        // After a match that ends the search, the positions it covers are not
        // worth searching.
        let mut covered = start;
        for position in start..data.len() {
            let first = all.len();
            let keep = position >= covered;
            matcher.insert_and_find(data, position, level.depth, level.nice, |token| {
                if keep {
                    all.push(Found::new(token));
                }
            });
            if let Some(found) = all[first..].last() {
                let length = found.length();
                if length >= level.nice as usize {
                    covered = position + length;
                }
            }
            ends.push(all.len());
        }
        Self { all, ends }
    }

    fn at(&self, i: usize) -> &[Found] {
        let start = if i == 0 { 0 } else { self.ends[i - 1] };
        &self.all[start..self.ends[i]]
    }
}

/// Turns `data[start..]` into tokens, which may refer to the bytes before
/// `start`.
pub fn parse(data: &[u8], start: usize, level: &Level, passes: u32, rounds: u32) -> Vec<Token> {
    let matches = Matches::find(data, start, level);
    let segment = &data[start..];
    let mut scratch = Scratch::default();

    let mut tokens = if passes == 1 {
        // Too few passes to correct costs that are only supposed: the tokens
        // of the lazy parser are a better start. With more passes they are
        // not, because the result stays too close to them.
        let lazy = Level {
            parser: Parser::Lazy,
            ..*level
        };
        parse::parse(data, start, &lazy)
    } else {
        scratch.cheapest(segment, 0, &matches, &Costs::initial(segment))
    };
    tokens = {
        let costs = Costs::new(&Histogram::of(&tokens));
        scratch.cheapest(segment, 0, &matches, &costs)
    };
    for _ in 0..rounds {
        let mut improved = Vec::with_capacity(tokens.len());
        let mut offset = 0_usize;
        for range in split(&tokens, level) {
            let block = tokens[range].to_vec();
            let length: usize = block.iter().map(|t| t.span()).sum();
            let bytes = &segment[offset..offset + length];
            improved.extend(improve(
                &mut scratch,
                bytes,
                offset,
                &matches,
                block,
                passes,
            ));
            offset += length;
        }
        tokens = improved;
    }
    tokens
}

/// Repeats the parsing of one block and returns the smallest result; on a
/// tie, the first.
fn improve(
    scratch: &mut Scratch,
    bytes: &[u8],
    offset: usize,
    matches: &Matches,
    block: Vec<Token>,
    passes: u32,
) -> Vec<Token> {
    let mut best_size = Plan::new(&block, bytes.len()).size;
    let mut costs = Costs::new(&Histogram::of(&block));
    let mut best = block;
    let mut previous_size = best_size;
    for _ in 0..passes {
        let tokens = scratch.cheapest(bytes, offset, matches, &costs);
        let size = Plan::new(&tokens, bytes.len()).size;
        costs = Costs::new(&Histogram::of(&tokens));
        if size < best_size {
            best_size = size;
            best = tokens;
        }
        // The costs have settled.
        if size == previous_size {
            break;
        }
        previous_size = size;
    }
    best
}

/// Buffers reused by every pass.
#[derive(Default)]
struct Scratch {
    /// The cost from each position to the end.
    cost: Vec<u32>,
    /// The first token of the cheapest way from each position.
    choice: Vec<Token>,
}

impl Scratch {
    /// The cheapest tokens for `bytes`, which start at `offset` in the
    /// segment. On a tie literals are preferred, then short matches.
    fn cheapest(
        &mut self,
        bytes: &[u8],
        offset: usize,
        matches: &Matches,
        costs: &Costs,
    ) -> Vec<Token> {
        let end = bytes.len();
        self.cost.clear();
        self.cost.resize(end + 1, 0);
        self.choice.clear();
        self.choice.resize(end, Token::literal(0));
        for i in (0..end).rev() {
            let mut best = costs.literal[usize::from(bytes[i])] + self.cost[i + 1];
            let mut choice = Token::literal(bytes[i]);
            // The first length that the matches before did not cover.
            let mut first = MIN_MATCH as usize;
            let after = &self.cost[i..];
            for found in matches.at(offset + i) {
                let last = found.length().min(after.len() - 1);
                // The block ends before any longer match.
                if first > last {
                    break;
                }
                let distance_cost = costs.distance[found.distance_symbol()];
                let totals = costs.length[first..=last].iter().zip(&after[first..=last]);
                for (n, (length_cost, rest)) in (first..).zip(totals) {
                    let total = distance_cost + length_cost + rest;
                    if total < best {
                        best = total;
                        choice = found.shortened_to(n);
                    }
                }
                first = last + 1;
            }
            self.cost[i] = best;
            self.choice[i] = choice;
        }
        let mut tokens = Vec::new();
        let mut i = 0_usize;
        while i < end {
            tokens.push(self.choice[i]);
            i += self.choice[i].span();
        }
        tokens
    }
}

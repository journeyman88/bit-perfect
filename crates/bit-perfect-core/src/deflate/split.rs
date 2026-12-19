// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Division of the tokens into blocks.

use std::ops::Range;

use crate::primitives::cost;

use super::level::{Level, Parser};
use super::symbols::{Histogram, Token};

struct Part {
    tokens: Range<usize>,
    histogram: Histogram,
    cost: u64,
}

/// The ranges of `tokens` that are estimated to be cheaper as separate blocks.
///
/// It starts from short parts and joins neighbors while this makes them
/// smaller: at high efforts the best pair first, otherwise in order.
pub fn split(tokens: &[Token], level: &Level) -> Vec<Range<usize>> {
    let mut parts: Vec<Part> = Vec::new();
    let best_first = matches!(level.parser, Parser::Optimal { .. });
    for (i, chunk) in tokens.chunks(level.chunk).enumerate() {
        let start = i * level.chunk;
        let histogram = Histogram::of(chunk);
        let part = Part {
            tokens: start..start + chunk.len(),
            cost: estimate(&histogram),
            histogram,
        };
        match parts.last_mut() {
            Some(last) if !best_first && gain(last, &part) >= 0 => join(last, &part),
            _ => parts.push(part),
        }
    }
    if best_first {
        join_best_first(&mut parts);
    }
    parts.into_iter().map(|part| part.tokens).collect()
}

fn join_best_first(parts: &mut Vec<Part>) {
    let mut gains: Vec<i64> = parts.windows(2).map(|w| gain(&w[0], &w[1])).collect();
    loop {
        // The first of the largest.
        let mut best: Option<(usize, i64)> = None;
        for (i, &gain) in gains.iter().enumerate() {
            if gain >= best.map_or(0, |(_, g)| g + 1) {
                best = Some((i, gain));
            }
        }
        let Some((i, _)) = best else {
            return;
        };
        let next = parts.remove(i + 1);
        join(&mut parts[i], &next);
        gains.remove(i);
        if i > 0 {
            gains[i - 1] = gain(&parts[i - 1], &parts[i]);
        }
        if i < gains.len() {
            gains[i] = gain(&parts[i], &parts[i + 1]);
        }
    }
}

/// How much smaller the two parts are as one block.
fn gain(a: &Part, b: &Part) -> i64 {
    let mut histogram = a.histogram.clone();
    histogram.add(&b.histogram);
    (a.cost + b.cost).cast_signed() - estimate(&histogram).cast_signed()
}

fn join(a: &mut Part, b: &Part) {
    a.tokens.end = b.tokens.end;
    a.histogram.add(&b.histogram);
    a.cost = estimate(&a.histogram);
}

/// The estimated size of a block, without the extra bits, which do not depend
/// on the division.
fn estimate(histogram: &Histogram) -> u64 {
    /// Fixed part of the header, and the part for each symbol used.
    const HEADER_BITS: u64 = 60;
    const SYMBOL_BITS: u64 = 4;
    let used = |frequencies: &[u32]| frequencies.iter().filter(|&&f| f > 0).count() as u64;
    let symbols = used(&histogram.litlen) + used(&histogram.distance);
    cost::entropy(&histogram.litlen)
        + cost::entropy(&histogram.distance)
        + ((HEADER_BITS + SYMBOL_BITS * symbols) << cost::LOG2_FRACTION_BITS)
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Greedy and lazy parsing.

use super::level::{Level, Parser};
use super::matcher::ChainMatcher;
use super::running::RunningCosts;
use super::symbols::{MIN_MATCH, Token};

/// Turns `data[start..]` into tokens, which may refer to the bytes before
/// `start`.
pub fn parse(data: &[u8], start: usize, level: &Level) -> Vec<Token> {
    let lazy = level.parser == Parser::Lazy;
    let mut matcher = ChainMatcher::new();
    for position in 0..start {
        matcher.insert(data, position);
    }
    let mut costs = RunningCosts::new(&data[start..]);
    let mut tokens = Vec::new();
    let mut position = start;
    while position < data.len() {
        costs.update(&tokens);
        let found = matcher.insert_and_find(data, position, MIN_MATCH - 1, level.depth, level.nice);
        let found = found.filter(|&found| costs.pays_off(&data[position..], found));
        let Some(mut best) = found else {
            tokens.push(Token::literal(data[position]));
            position += 1;
            continue;
        };
        // The positions before this one are already in the matcher.
        let mut inserted = position + 1;
        while lazy && best.0 < level.nice && inserted < data.len() {
            let next =
                matcher.insert_and_find(data, inserted, best.0 - 1, level.depth / 2, level.nice);
            inserted += 1;
            match next {
                Some(next)
                    if is_better(next, best) && costs.pays_off(&data[position + 1..], next) =>
                {
                    tokens.push(Token::literal(data[position]));
                    position += 1;
                    best = next;
                }
                _ => break,
            }
        }
        tokens.push(Token::new_match(best.0, best.1));
        position += best.0 as usize;
        for skipped in inserted..position {
            matcher.insert(data, skipped);
        }
    }
    tokens
}

/// True if it is worth writing a literal to use `next` instead of `current`:
/// a byte more is worth four doublings of the distance.
fn is_better(next: (u32, u32), current: (u32, u32)) -> bool {
    4 * next.0 + current.1.ilog2() > 4 * current.0 + next.1.ilog2() + 2
}

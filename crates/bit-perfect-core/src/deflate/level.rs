// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What each effort means, in amounts of work.
//!
//! Every number here affects the output.

use crate::Effort;

/// How the input is turned into literals and matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parser {
    /// Takes the longest match at each position.
    Greedy,
    /// Looks for a better match at the next position first.
    Lazy,
    /// Finds the cheapest sequence for the estimated costs, then estimates
    /// them again.
    Optimal {
        /// Passes on each block, after the one on the whole segment.
        passes: u32,
        /// Times the division into blocks is repeated. With none, the pass on
        /// the whole segment is the only one.
        rounds: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    /// Length of the parts of the input that are compressed independently.
    pub segment: usize,
    pub parser: Parser,
    /// Candidates to compare at each position.
    pub depth: u32,
    /// A match this long ends the search.
    pub nice: u32,
    /// Tokens in the smallest block considered.
    pub chunk: usize,
}

impl Level {
    pub fn new(effort: Effort) -> Self {
        let lazy = |depth, nice, chunk| Self {
            segment: 128 << 10_u32,
            parser: Parser::Lazy,
            depth,
            nice,
            chunk,
        };
        let optimal = |depth, nice, passes, rounds, chunk| Self {
            segment: 256 << 10_u32,
            parser: Parser::Optimal { passes, rounds },
            depth,
            nice,
            chunk,
        };
        match effort.level() {
            0 => Self {
                parser: Parser::Greedy,
                ..lazy(1, 32, 16384)
            },
            1 => Self {
                parser: Parser::Greedy,
                ..lazy(4, 32, 8192)
            },
            2 => lazy(6, 32, 8192),
            3 => lazy(12, 48, 8192),
            4 => lazy(24, 96, 4096),
            5 => optimal(8, 64, 0, 0, 4096),
            6 => optimal(16, 130, 1, 1, 2048),
            7 => optimal(24, 130, 1, 1, 2048),
            8 => optimal(64, 258, 3, 2, 1024),
            _ => optimal(200, 258, 6, 3, 1024),
        }
    }
}

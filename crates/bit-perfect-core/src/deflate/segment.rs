// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compression in independent segments, and their joining.

use std::ops::Range;

use crate::primitives::bits::{BitWriter, Bits};
use crate::primitives::parallel;

use super::DeflateOptions;
use super::block::{MAX_STORED, Plan, stored_size};
use super::level::{Level, Parser};
use super::matcher::WINDOW;
use super::split::split;
use super::{optimal, parse};

/// A part of the stream.
enum Piece {
    /// Whole blocks.
    Blocks(Bits),
    /// Bytes of the input to store. The blocks are written when the pieces
    /// are joined, because their padding depends on what comes before.
    Stored(Range<usize>),
}

/// Compresses `data` and appends the stream to `output`.
pub fn compress(output: Vec<u8>, data: &[u8], options: &DeflateOptions) -> Vec<u8> {
    let level = Level::new(options.effort);
    let segments: Vec<Range<usize>> = (0..data.len().max(1))
        .step_by(level.segment)
        .map(|start| start..data.len().min(start + level.segment))
        .collect();
    let pieces = parallel::map(&segments, options.single_thread, |segment| {
        compress_segment(data, segment.clone(), &level)
    });
    join(output, data, pieces.into_iter().flatten())
}

fn compress_segment(data: &[u8], segment: Range<usize>, level: &Level) -> Vec<Piece> {
    let is_last = segment.end == data.len();
    let history = segment.start.saturating_sub(WINDOW);
    let visible = &data[history..segment.end];
    let start = segment.start - history;
    let tokens = match level.parser {
        Parser::Greedy | Parser::Lazy => parse::parse(visible, start, level),
        Parser::Optimal { passes, rounds } => optimal::parse(visible, start, level, passes, rounds),
    };

    let mut blocks = Vec::new();
    let mut position = segment.start;
    for range in split(&tokens, level) {
        let tokens = &tokens[range];
        let length: usize = tokens.iter().map(|t| t.span()).sum();
        let bytes = position..position + length;
        blocks.push((Plan::new(tokens, length), tokens, bytes));
        position += length;
    }
    if blocks.is_empty() {
        // Only for an empty input: a stream needs a block.
        blocks.push((Plan::new(&[], 0), &[], segment.clone()));
    }
    // Many small blocks could cost more than storing everything.
    let size: u64 = blocks.iter().map(|(plan, ..)| plan.size).sum();
    if size > stored_size(segment.len()) {
        return vec![Piece::Stored(segment)];
    }

    let mut pieces = Vec::new();
    let mut writer = BitWriter::new();
    let count = blocks.len();
    for (i, (plan, tokens, bytes)) in blocks.into_iter().enumerate() {
        if plan.is_stored() {
            if !writer.is_empty() {
                pieces.push(Piece::Blocks(std::mem::take(&mut writer).into_bits()));
            }
            pieces.push(Piece::Stored(bytes));
        } else {
            plan.write(&mut writer, tokens, is_last && i + 1 == count);
        }
    }
    if !writer.is_empty() {
        pieces.push(Piece::Blocks(writer.into_bits()));
    }
    pieces
}

fn join(output: Vec<u8>, data: &[u8], pieces: impl Iterator<Item = Piece>) -> Vec<u8> {
    let mut writer = BitWriter::after(output);
    // Neighboring ranges are stored together, in fewer blocks.
    let mut stored = 0..0_usize;
    for piece in pieces {
        match piece {
            Piece::Stored(range) if stored.is_empty() => stored = range,
            Piece::Stored(range) => stored.end = range.end,
            Piece::Blocks(bits) => {
                write_stored(&mut writer, &data[stored.clone()], false);
                stored = 0..0;
                writer.write_bits(&bits);
            }
        }
    }
    write_stored(&mut writer, &data[stored], true);
    writer.into_bytes()
}

/// Writes nothing if `bytes` is empty.
fn write_stored(writer: &mut BitWriter, bytes: &[u8], is_final: bool) {
    let mut blocks = bytes.chunks(MAX_STORED).peekable();
    while let Some(block) = blocks.next() {
        let length = u32::try_from(block.len()).expect("at most 65535");
        writer.write(u32::from(is_final && blocks.peek().is_none()), 3);
        writer.align();
        writer.write(length, 16);
        writer.write(length ^ 0xffff, 16);
        writer.write_bytes(block);
    }
}

#[cfg(test)]
mod tests {
    use super::super::deflate;
    use super::super::matcher::steps;
    use super::super::symbols::Token;
    use super::*;
    use crate::Effort;
    use bit_perfect_conformance::bytes;
    use bit_perfect_conformance::inflate::{self, Format};

    fn options(effort: u8) -> DeflateOptions {
        DeflateOptions::default()
            .with_effort(Effort::new(effort).unwrap())
            .with_single_thread(true)
    }

    #[test]
    fn stored_blocks_follow_any_bit() {
        let mut offsets = [false; 8];
        for count in 1..=8_usize {
            // With the fixed codes these literals take 9 bits.
            let literals = vec![200_u8; count];
            let tokens: Vec<Token> = literals.iter().map(|&b| Token::literal(b)).collect();
            // A length that makes storing look expensive.
            let plan = Plan::new(&tokens, 1000);
            let blocks = |is_final| {
                let mut writer = BitWriter::new();
                plan.write(&mut writer, &tokens, is_final);
                Piece::Blocks(writer.into_bits())
            };
            let data = [literals.as_slice(), b"stored", b" twice"].concat();
            let first = count..count + 6;
            let second = count + 6..count + 12;

            let Piece::Blocks(bits) = blocks(false) else {
                unreachable!()
            };
            offsets[usize::try_from(bits.len() % 8).unwrap()] = true;
            let pieces = [
                blocks(false),
                Piece::Stored(first.clone()),
                Piece::Stored(second.clone()),
            ];
            let stream = join(Vec::new(), &data, pieces.into_iter());
            assert_eq!(inflate::check(&stream, Format::Deflate, &data), Ok(()));

            let pieces = [
                blocks(false),
                Piece::Stored(first),
                Piece::Stored(second),
                blocks(true),
            ];
            let data = [data.as_slice(), &literals].concat();
            let stream = join(Vec::new(), &data, pieces.into_iter());
            assert_eq!(inflate::check(&stream, Format::Deflate, &data), Ok(()));
        }
        // 10 bits and 9 for each literal: every offset occurs.
        assert_eq!(offsets, [true; 8]);
    }

    #[test]
    fn search_steps_are_limited() {
        for effort in 0..=9_u8 {
            let level = Level::new(Effort::new(effort).unwrap());
            for length in [300_000, 600_000_usize] {
                for (name, data) in bytes::hostile(length) {
                    steps::take();
                    let _ = deflate(&data, &options(effort));
                    let steps = steps::take();
                    // Each position is searched once, or twice if it is in
                    // the history of the next segment.
                    let segments = length.div_ceil(level.segment);
                    let positions = length + (segments - 1) * WINDOW;
                    // The optimal parser may start from the lazy one, which
                    // searches too.
                    let searches = match level.parser {
                        Parser::Optimal { passes: 0 | 1, .. } => 2,
                        _ => 1,
                    };
                    let limit = positions as u64 * searches * u64::from(level.depth);
                    assert!(steps > 0, "{name} at effort {effort}: no search");
                    assert!(
                        steps <= limit,
                        "{name} at effort {effort}: {steps} steps, more than {limit}"
                    );
                }
            }
        }
    }

    #[test]
    fn single_thread_works_on_the_calling_thread() {
        let data = bytes::text(1_000_000);
        steps::take();
        let single = deflate(&data, &options(1));
        let here = steps::take();
        // Outside a pool, parallel work runs on the threads of the pool.
        let parallel = deflate(&data, &options(1).with_single_thread(false));
        assert_eq!(steps::take(), 0);
        assert_eq!(single, parallel);

        // Inside a pool, with other threads ready to take work.
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();
        let in_pool = pool.install(|| {
            steps::take();
            let _ = deflate(&data, &options(1));
            steps::take()
        });
        assert_eq!(in_pool, here, "some steps ran on other threads");
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Writing of blocks in their cheapest form.

use std::sync::LazyLock;

use crate::primitives::bits::BitWriter;
use crate::primitives::huffman;

use super::symbols::{
    DISTANCE_SYMBOLS, END_OF_BLOCK, Histogram, LITLEN_SYMBOLS, Token, distance_extra_bits,
    distance_symbol, length_extra_bits, length_symbol,
};

/// The most bytes in a stored block.
pub const MAX_STORED: usize = 65535;

/// Order in which the lengths of the code length code are written.
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The size in bits of `length` bytes written as stored blocks, with the
/// largest padding that may be needed before the first.
pub fn stored_size(length: usize) -> u64 {
    let blocks = length.div_ceil(MAX_STORED).max(1) as u64;
    // Flags, padding, length and its complement. After the first block the
    // position is at a byte boundary.
    let headers = (3 + 7 + 32) + (blocks - 1) * (8 + 32);
    headers + length as u64 * 8
}

/// The two codes of a block, ready to be written.
struct Codes {
    litlen: Vec<(u16, u8)>,
    distance: Vec<(u16, u8)>,
}

impl Codes {
    fn new(litlen: &[u8], distance: &[u8]) -> Self {
        let join = |lengths: &[u8]| {
            let codes = huffman::canonical_codes(lengths);
            codes.into_iter().zip(lengths.iter().copied()).collect()
        };
        Self {
            litlen: join(litlen),
            distance: join(distance),
        }
    }
}

/// A symbol of the description of the codes, with its extra bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    symbol: u8,
    extra: u32,
    extra_bits: u32,
}

/// Dynamic codes, with their description.
struct Dynamic {
    litlen: Vec<u8>,
    distance: Vec<u8>,
    runs: Vec<Run>,
    /// Lengths of the code of `runs`.
    run_lengths: Vec<u8>,
    /// How many of them are written.
    run_lengths_used: usize,
}

impl Dynamic {
    /// `histogram` must count the end of the block.
    fn new(histogram: &Histogram) -> Self {
        let mut litlen = huffman::code_lengths(&histogram.litlen, 15);
        let mut distance = huffman::code_lengths(&histogram.distance, 15);
        huffman::complete(&mut litlen);
        huffman::complete(&mut distance);
        trim(&mut litlen, 257);
        trim(&mut distance, 1);

        let runs = encode_runs(&[litlen.as_slice(), &distance].concat());
        let mut frequencies = [0_u32; 19];
        for run in &runs {
            frequencies[usize::from(run.symbol)] += 1;
        }
        let mut run_lengths = huffman::code_lengths(&frequencies, 7);
        huffman::complete(&mut run_lengths);
        let last = CODE_LENGTH_ORDER.iter().rposition(|&s| run_lengths[s] > 0);
        Self {
            litlen,
            distance,
            runs,
            run_lengths,
            run_lengths_used: last.map_or(4, |i| (i + 1).max(4)),
        }
    }

    /// Size in bits of the description of the codes.
    fn header_size(&self) -> u64 {
        let runs = self.runs.iter().map(|run| {
            u64::from(self.run_lengths[usize::from(run.symbol)]) + u64::from(run.extra_bits)
        });
        5 + 5 + 4 + 3 * self.run_lengths_used as u64 + runs.sum::<u64>()
    }

    fn write_header(&self, writer: &mut BitWriter) {
        let count = |n: usize| u32::try_from(n).expect("a few hundred symbols");
        writer.write(count(self.litlen.len() - 257), 5);
        writer.write(count(self.distance.len() - 1), 5);
        writer.write(count(self.run_lengths_used - 4), 4);
        for &symbol in &CODE_LENGTH_ORDER[..self.run_lengths_used] {
            writer.write(u32::from(self.run_lengths[symbol]), 3);
        }
        let codes = huffman::canonical_codes(&self.run_lengths);
        for run in &self.runs {
            let symbol = usize::from(run.symbol);
            writer.write(
                u32::from(codes[symbol]),
                u32::from(self.run_lengths[symbol]),
            );
            writer.write(run.extra, run.extra_bits);
        }
    }
}

/// Removes the final zeros, but leaves at least `min` items.
fn trim(lengths: &mut Vec<u8>, min: usize) {
    let used = lengths.iter().rposition(|&l| l > 0).map_or(0, |i| i + 1);
    lengths.truncate(used.max(min));
}

/// Describes `lengths` with repetitions (RFC 1951, section 3.2.7).
fn encode_runs(lengths: &[u8]) -> Vec<Run> {
    let mut runs = Vec::new();
    for group in lengths.chunk_by(|a, b| a == b) {
        let length = group[0];
        let mut left = u32::try_from(group.len()).expect("a few hundred symbols");
        if length == 0 {
            while left >= 11 {
                let n = left.min(138);
                runs.push(Run {
                    symbol: 18,
                    extra: n - 11,
                    extra_bits: 7,
                });
                left -= n;
            }
            if left >= 3 {
                runs.push(Run {
                    symbol: 17,
                    extra: left - 3,
                    extra_bits: 3,
                });
                left = 0;
            }
        } else {
            runs.push(Run {
                symbol: length,
                extra: 0,
                extra_bits: 0,
            });
            left -= 1;
            while left >= 3 {
                let n = left.min(6);
                runs.push(Run {
                    symbol: 16,
                    extra: n - 3,
                    extra_bits: 2,
                });
                left -= n;
            }
        }
        for _ in 0..left {
            runs.push(Run {
                symbol: length,
                extra: 0,
                extra_bits: 0,
            });
        }
    }
    runs
}

static FIXED_LITLEN: LazyLock<Vec<u8>> = LazyLock::new(|| {
    // Includes two symbols that never occur but take part in the code.
    [vec![8; 144], vec![9; 112], vec![7; 24], vec![8; 8]].concat()
});
/// Includes two symbols that never occur.
const FIXED_DISTANCE: [u8; DISTANCE_SYMBOLS + 2] = [5; DISTANCE_SYMBOLS + 2];

/// Size in bits of the symbols of `histogram`, with their extra bits.
fn data_size(histogram: &Histogram, litlen: &[u8], distance: &[u8]) -> u64 {
    let mut size = 0_u64;
    for (i, (&f, &length)) in histogram.litlen.iter().zip(litlen).enumerate() {
        let extra_bits = if i > END_OF_BLOCK {
            length_extra_bits(i - 257)
        } else {
            0
        };
        size += u64::from(f) * u64::from(u32::from(length) + extra_bits);
    }
    for (i, (&f, &length)) in histogram.distance.iter().zip(distance).enumerate() {
        size += u64::from(f) * u64::from(u32::from(length) + distance_extra_bits(i));
    }
    size
}

/// A block and the size of its cheapest form. On a tie the order is stored,
/// fixed, dynamic.
pub struct Plan {
    form: Form,
    /// In bits.
    pub size: u64,
}

enum Form {
    Stored,
    Fixed,
    Dynamic(Box<Dynamic>),
}

impl Plan {
    /// `length` is the number of bytes that `tokens` stand for.
    pub fn new(tokens: &[Token], length: usize) -> Self {
        let mut histogram = Histogram::of(tokens);
        histogram.litlen[END_OF_BLOCK] = 1;

        let mut plan = Self {
            form: Form::Stored,
            size: stored_size(length),
        };
        let size = 3 + data_size(&histogram, &FIXED_LITLEN, &FIXED_DISTANCE);
        if size < plan.size {
            plan = Self {
                form: Form::Fixed,
                size,
            };
        }
        let dynamic = Dynamic::new(&histogram);
        let size =
            3 + dynamic.header_size() + data_size(&histogram, &dynamic.litlen, &dynamic.distance);
        if size < plan.size {
            let form = Form::Dynamic(Box::new(dynamic));
            plan = Self { form, size };
        }
        plan
    }

    pub fn is_stored(&self) -> bool {
        matches!(self.form, Form::Stored)
    }

    /// Writes a block that is not stored. `tokens` must be the same as in
    /// [`new`](Self::new).
    pub fn write(&self, writer: &mut BitWriter, tokens: &[Token], is_final: bool) {
        writer.write(u32::from(is_final), 1);
        let codes = match &self.form {
            Form::Stored => unreachable!("stored blocks have no tokens"),
            Form::Fixed => {
                writer.write(1, 2);
                Codes::new(&FIXED_LITLEN, &FIXED_DISTANCE)
            }
            Form::Dynamic(dynamic) => {
                writer.write(2, 2);
                dynamic.write_header(writer);
                Codes::new(&dynamic.litlen, &dynamic.distance)
            }
        };
        let mut put = |(code, length): (u16, u8), extra: u32, extra_bits: u32| {
            let length = u32::from(length);
            writer.write(u32::from(code) | extra << length, length + extra_bits);
        };
        for token in tokens {
            match token.parts() {
                (byte, 0) => put(codes.litlen[byte as usize], 0, 0),
                (length, distance) => {
                    let coded = length_symbol(length);
                    put(codes.litlen[coded.symbol], coded.extra, coded.extra_bits);
                    let coded = distance_symbol(distance);
                    put(codes.distance[coded.symbol], coded.extra, coded.extra_bits);
                }
            }
        }
        put(codes.litlen[END_OF_BLOCK], 0, 0);
    }
}

const _: () = assert!(LITLEN_SYMBOLS + 2 == 144 + 112 + 24 + 8);

#[cfg(test)]
mod tests {
    use super::*;

    fn kraft(lengths: &[u8]) -> u32 {
        lengths
            .iter()
            .filter(|&&l| l > 0)
            .map(|&l| 1 << (15 - l))
            .sum()
    }

    #[test]
    fn every_code_is_complete() {
        let literals: Vec<Token> = (0..=255_u8).map(Token::literal).collect();
        let one_distance = [Token::literal(1), Token::new_match(3, 1)];
        for tokens in [&[], &literals[..1], &literals, &one_distance] {
            let mut histogram = Histogram::of(tokens);
            histogram.litlen[END_OF_BLOCK] = 1;
            let dynamic = Dynamic::new(&histogram);
            for lengths in [&dynamic.litlen, &dynamic.distance, &dynamic.run_lengths] {
                assert_eq!(kraft(lengths), 1 << 15_u32);
            }
        }
    }

    #[test]
    fn runs_describe_the_lengths() {
        for zeros in 0..300_usize {
            for repeated in 1..20_usize {
                let lengths = [vec![5; repeated], vec![0; zeros], vec![7]].concat();
                let mut decoded: Vec<u8> = Vec::new();
                for run in encode_runs(&lengths) {
                    let (value, count) = match run.symbol {
                        16 => (*decoded.last().unwrap(), run.extra + 3),
                        17 => (0, run.extra + 3),
                        18 => (0, run.extra + 11),
                        length => (length, 1),
                    };
                    assert!(run.extra < 1 << run.extra_bits);
                    decoded.extend((0..count).map(|_| value));
                }
                assert_eq!(decoded, lengths);
            }
        }
    }

    #[test]
    fn planned_size_is_the_written_size() {
        let mut tokens: Vec<Token> = (0..=255_u8).map(|b| Token::literal(b % 11)).collect();
        tokens.extend((3..=258_u32).map(|n| Token::new_match(n, n * n % 32768 + 1)));
        for tokens in [&tokens[..], &tokens[..1], &tokens[250..260]] {
            let plan = Plan::new(tokens, 1 << 20_u32);
            let mut writer = BitWriter::new();
            plan.write(&mut writer, tokens, false);
            assert_eq!(writer.len(), plan.size);
        }
    }
}

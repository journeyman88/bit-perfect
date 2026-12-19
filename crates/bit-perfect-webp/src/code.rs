// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Prefix codes and their description.

use bit_perfect_core::primitives::bits::BitWriter;
use bit_perfect_core::primitives::huffman;

/// Order in which the lengths of the code of the lengths are written.
const LENGTH_ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

/// A symbol of the description, with its extra bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    symbol: u8,
    extra: u32,
    extra_bits: u32,
}

#[derive(Debug, Clone)]
enum Description {
    /// At most two symbols below 256.
    Short(Vec<u32>),
    Long(Long),
}

#[derive(Debug, Clone)]
struct Long {
    runs: Vec<Run>,
    /// The number of runs is written, because the last ones are left out.
    counted: bool,
    /// Lengths of the code of `runs`.
    lengths: Vec<u8>,
    /// How many of them are written.
    lengths_used: usize,
}

/// A prefix code for the symbols of an alphabet.
#[derive(Debug, Clone)]
pub struct Code {
    description: Description,
    /// The code of each symbol and its bits. A symbol alone has none.
    codes: Vec<(u16, u8)>,
    /// Bits of the description and of all the symbols.
    pub size: u64,
}

impl Code {
    /// The best code for symbols that occur `frequencies` times. With
    /// `thorough`, also tries codes that are easier to describe.
    pub fn new(frequencies: &[u32], thorough: bool) -> Self {
        let used: Vec<u32> = (0_u32..)
            .zip(frequencies)
            .filter(|&(_, &f)| f > 0)
            .map(|(symbol, _)| symbol)
            .collect();
        if used.len() <= 2 && used.iter().all(|&symbol| symbol < 256) {
            return Self::short(used, frequencies);
        }
        let exact = Self::long(huffman::code_lengths(frequencies, 15), frequencies);
        if !thorough || used.len() <= 2 {
            return exact;
        }
        let smooth = smoothed(frequencies);
        let smooth = Self::long(huffman::code_lengths(&smooth, 15), frequencies);
        if smooth.size < exact.size {
            smooth
        } else {
            exact
        }
    }

    fn short(used: Vec<u32>, frequencies: &[u32]) -> Self {
        let mut lengths = vec![0_u8; frequencies.len()];
        for &symbol in &used {
            lengths[symbol as usize] = 1;
        }
        let used = if used.is_empty() { vec![0] } else { used };
        let mut size = 1 + 1 + 1 + if used[0] <= 1 { 1 } else { 8 };
        if used.len() == 2 {
            size += 8 + frequencies.iter().map(|&f| u64::from(f)).sum::<u64>();
        }
        Self {
            codes: codes(&lengths),
            description: Description::Short(used),
            size,
        }
    }

    fn long(lengths: Vec<u8>, frequencies: &[u32]) -> Self {
        let codes = codes(&lengths);
        let long = Long::new(&lengths);
        let symbols = frequencies.iter().zip(&codes);
        let symbols = symbols.map(|(&f, &(_, length))| u64::from(f) * u64::from(length));
        Self {
            size: long.size() + symbols.sum::<u64>(),
            description: Description::Long(long),
            codes,
        }
    }

    pub fn write_description(&self, writer: &mut BitWriter) {
        match &self.description {
            Description::Short(symbols) => {
                writer.write(1, 1);
                writer.write(u32::from(symbols.len() == 2), 1);
                let is_byte = symbols[0] > 1;
                writer.write(u32::from(is_byte), 1);
                writer.write(symbols[0], if is_byte { 8 } else { 1 });
                for &symbol in &symbols[1..] {
                    writer.write(symbol, 8);
                }
            }
            Description::Long(long) => long.write(writer),
        }
    }

    /// The code of a symbol and its length.
    #[inline]
    pub fn get(&self, symbol: usize) -> (u32, u32) {
        let (code, length) = self.codes[symbol];
        (u32::from(code), u32::from(length))
    }
}

/// The codes with their lengths: none if only one symbol is used.
fn codes(lengths: &[u8]) -> Vec<(u16, u8)> {
    if lengths.iter().filter(|&&l| l > 0).count() < 2 {
        return vec![(0, 0); lengths.len()];
    }
    let codes = huffman::canonical_codes(lengths);
    codes.into_iter().zip(lengths.iter().copied()).collect()
}

impl Long {
    fn new(lengths: &[u8]) -> Self {
        let all = Self::with_runs(encode_runs(lengths), false);
        let used = lengths.iter().rposition(|&l| l > 0).map_or(0, |i| i + 1);
        let trimmed = encode_runs(&lengths[..used]);
        if trimmed.len() < 2 {
            return all;
        }
        let trimmed = Self::with_runs(trimmed, true);
        if trimmed.size() < all.size() {
            trimmed
        } else {
            all
        }
    }

    fn with_runs(runs: Vec<Run>, counted: bool) -> Self {
        let mut frequencies = [0_u32; 19];
        for run in &runs {
            frequencies[usize::from(run.symbol)] += 1;
        }
        let lengths = huffman::code_lengths(&frequencies, 7);
        let last = LENGTH_ORDER.iter().rposition(|&s| lengths[s] > 0);
        Self {
            runs,
            counted,
            lengths,
            lengths_used: last.map_or(4, |i| (i + 1).max(4)),
        }
    }

    /// The bits for the number of runs, which are even and at least 2.
    fn count_bits(&self) -> u32 {
        let count = u32::try_from(self.runs.len() - 2).expect("a few thousand symbols");
        (u32::BITS - count.leading_zeros())
            .next_multiple_of(2)
            .max(2)
    }

    fn size(&self) -> u64 {
        let codes = codes(&self.lengths);
        let runs = self
            .runs
            .iter()
            .map(|run| u64::from(codes[usize::from(run.symbol)].1) + u64::from(run.extra_bits));
        let count = if self.counted {
            3 + u64::from(self.count_bits())
        } else {
            0
        };
        1 + 4 + 3 * self.lengths_used as u64 + 1 + count + runs.sum::<u64>()
    }

    fn write(&self, writer: &mut BitWriter) {
        let small = |n: usize| u32::try_from(n).expect("a few thousand symbols");
        writer.write(0, 1);
        writer.write(small(self.lengths_used - 4), 4);
        for &symbol in &LENGTH_ORDER[..self.lengths_used] {
            writer.write(u32::from(self.lengths[symbol]), 3);
        }
        writer.write(u32::from(self.counted), 1);
        if self.counted {
            let bits = self.count_bits();
            writer.write((bits - 2) / 2, 3);
            writer.write(small(self.runs.len() - 2), bits);
        }
        let codes = codes(&self.lengths);
        for run in &self.runs {
            let (code, length) = codes[usize::from(run.symbol)];
            writer.write(u32::from(code), u32::from(length));
            writer.write(run.extra, run.extra_bits);
        }
    }
}

/// Describes `lengths` with repetitions (RFC 9649, section 3.7.2.1.2).
fn encode_runs(lengths: &[u8]) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut run = |symbol, extra, extra_bits| {
        runs.push(Run {
            symbol,
            extra,
            extra_bits,
        });
    };
    // Zeros do not change the length that is repeated.
    let mut previous = 8_u8;
    for group in lengths.chunk_by(|a, b| a == b) {
        let length = group[0];
        let mut left = u32::try_from(group.len()).expect("a few thousand symbols");
        if length == 0 {
            while left >= 11 {
                let n = left.min(138);
                run(18, n - 11, 7);
                left -= n;
            }
            if left >= 3 {
                run(17, left - 3, 3);
                left = 0;
            }
        } else {
            if length != previous {
                run(length, 0, 0);
                left -= 1;
            }
            while left >= 3 {
                let n = left.min(6);
                run(16, n - 3, 2);
                left -= n;
            }
            previous = length;
        }
        for _ in 0..left {
            run(length, 0, 0);
        }
    }
    runs
}

/// Frequencies that give repeated lengths where the real ones are similar.
fn smoothed(frequencies: &[u32]) -> Vec<u32> {
    let mut smooth = frequencies.to_vec();
    let mut start = 0_usize;
    while start < smooth.len() {
        let first = frequencies[start];
        let (mut end, mut sum) = (start, 0_u64);
        // As long as each one is close to the average of those before.
        while end < frequencies.len() {
            let f = u64::from(frequencies[end]);
            let count = (end - start) as u64;
            let is_close = if first == 0 {
                f == 0
            } else {
                f > 0 && (count == 0 || (f * count).abs_diff(sum) * 4 <= sum + 4 * count)
            };
            if !is_close {
                break;
            }
            sum += f;
            end += 1;
        }
        let count = (end - start) as u64;
        if first > 0 && count >= 4 {
            let average = u32::try_from((sum + count / 2) / count).expect("at most the largest");
            smooth[start..end].fill(average.max(1));
        }
        start = end;
    }
    smooth
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Noise;

    fn description_bits(code: &Code) -> u64 {
        let mut writer = BitWriter::new();
        code.write_description(&mut writer);
        writer.into_bits().len()
    }

    fn check(frequencies: &[u32]) {
        for thorough in [false, true] {
            let code = Code::new(frequencies, thorough);
            let mut symbols = 0_u64;
            let used = frequencies.iter().filter(|&&f| f > 0).count();
            for (symbol, &f) in frequencies.iter().enumerate() {
                let (_, length) = code.get(symbol);
                assert!(length <= 15);
                assert_eq!(length > 0, f > 0 && used > 1, "{symbol}");
                symbols += u64::from(f) * u64::from(length);
            }
            assert_eq!(code.size, description_bits(&code) + symbols);
        }
    }

    #[test]
    fn the_size_is_the_one_written() {
        let mut noise = Noise(1);
        for alphabet in [40, 256, 280, 280 + 2048_usize] {
            check(&vec![0; alphabet]);
            check(&vec![3; alphabet]);
            for symbol in [0, 1, 2, 39, 255, 256, alphabet - 1] {
                if symbol < alphabet {
                    let mut frequencies = vec![0_u32; alphabet];
                    frequencies[symbol] = 7;
                    check(&frequencies);
                    frequencies[5] = 1;
                    check(&frequencies);
                    frequencies[9] = 100;
                    check(&frequencies);
                }
            }
            for limit in [2, 10, 1000] {
                let frequencies: Vec<u32> = (0..alphabet)
                    .map(|_| noise.below(limit) * noise.below(2))
                    .collect();
                check(&frequencies);
            }
            // So uneven that the lengths reach their limit.
            let mut frequencies = vec![0_u32; alphabet];
            for (i, f) in frequencies.iter_mut().take(28).enumerate() {
                *f = 1 << i;
            }
            check(&frequencies);
        }
    }

    #[test]
    fn a_code_alone_takes_no_space() {
        assert_eq!(Code::new(&[0; 256], true).size, 4);
        let mut frequencies = [0; 256];
        frequencies[1] = 1000;
        assert_eq!(Code::new(&frequencies, true).size, 4);
        frequencies[200] = 1;
        assert_eq!(Code::new(&frequencies, true).size, 4 + 8 + 1001);
    }
}

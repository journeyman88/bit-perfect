// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The building blocks shared by the codecs.

#![allow(clippy::default_numeric_fallback, clippy::cast_possible_truncation)]

use std::collections::BTreeSet;
use std::thread;
use std::time::Duration;

use bit_perfect_core::primitives::bits::{BitWriter, Bits};
use bit_perfect_core::primitives::{cost, huffman, parallel};

/// The bits of `bytes`, from the least significant.
fn unpack(bytes: &[u8], count: usize) -> Vec<bool> {
    (0..count)
        .map(|i| bytes[i / 8] >> (i % 8) & 1 == 1)
        .collect()
}

fn pattern(i: u32) -> u32 {
    i.wrapping_mul(0x9e37_79b1) ^ i << 7
}

#[test]
fn bits_are_written_from_the_least_significant() {
    let mut writer = BitWriter::new();
    let mut expected = Vec::new();
    for round in 0..40 {
        for count in 0..=32_u32 {
            let value = (u64::from(pattern(round * 33 + count)) & ((1 << count) - 1)) as u32;
            writer.write(value, count);
            expected.extend((0..count).map(|i| value >> i & 1 == 1));
            assert_eq!(writer.len(), expected.len() as u64);
        }
    }
    let bytes = writer.into_bytes();
    assert_eq!(bytes.len(), expected.len().div_ceil(8));
    assert_eq!(unpack(&bytes, expected.len()), expected);
}

#[test]
fn alignment_writes_zeros() {
    for offset in 0..=40_u32 {
        let mut writer = BitWriter::new();
        for _ in 0..offset {
            writer.write(1, 1);
        }
        writer.align();
        writer.write_bytes(&[0xab, 0xcd]);
        let whole = offset as usize / 8;
        let mut expected = vec![0xff; whole];
        if offset % 8 != 0 {
            expected.push((1 << (offset % 8)) - 1);
        }
        expected.extend([0xab, 0xcd]);
        assert_eq!(writer.into_bytes(), expected, "offset {offset}");
    }
}

/// `count` bits that depend on `seed`.
fn some_bits(seed: u32, count: u32) -> (Bits, Vec<bool>) {
    let mut writer = BitWriter::new();
    let values: Vec<bool> = (0..count)
        .map(|i| pattern(seed + i) >> 13 & 1 == 1)
        .collect();
    for &v in &values {
        writer.write(u32::from(v), 1);
    }
    (writer.into_bits(), values)
}

#[test]
fn sequences_join_at_every_offset() {
    for offset in 0..40 {
        for count in [0, 1, 7, 8, 9, 31, 32, 33, 64, 100] {
            let (first, mut expected) = some_bits(1, offset);
            let (second, values) = some_bits(1000, count);
            assert_eq!(second.len(), u64::from(count));
            expected.extend(values);
            let mut writer = BitWriter::new();
            writer.write_bits(&first);
            writer.write_bits(&second);
            let len = writer.len();
            assert_eq!(len, expected.len() as u64);
            assert_eq!(unpack(&writer.into_bytes(), expected.len()), expected);
        }
    }
}

/// The sum of 2^-length, in units of 2^-15.
fn kraft(lengths: &[u8]) -> u32 {
    lengths
        .iter()
        .filter(|&&l| l > 0)
        .map(|&l| 1 << (15 - l))
        .sum()
}

fn size(frequencies: &[u32], lengths: &[u8]) -> u64 {
    frequencies
        .iter()
        .zip(lengths)
        .map(|(&f, &l)| u64::from(f) * u64::from(l))
        .sum()
}

/// The smallest size of any code within the limit, by trying all the lengths.
fn best_size(frequencies: &[u32], max_length: u8, space: u32) -> Option<u64> {
    let Some((&first, rest)) = frequencies.split_first() else {
        return Some(0);
    };
    (1..=max_length)
        .filter(|&l| 1 << (15 - l) <= space)
        .filter_map(|l| {
            let rest = best_size(rest, max_length, space - (1 << (15 - l)))?;
            Some(rest + u64::from(first) * u64::from(l))
        })
        .min()
}

#[test]
fn code_lengths_are_optimal() {
    for seed in 0..60 {
        for count in 2..=6 {
            let frequencies: Vec<u32> = (0..count)
                .map(|i| 1 + (pattern(seed * 8 + i) >> 8) % [3, 20, 1000][seed as usize % 3])
                .collect();
            for max_length in 3..=5 {
                let lengths = huffman::code_lengths(&frequencies, max_length);
                assert!(lengths.iter().all(|&l| (1..=max_length).contains(&l)));
                assert_eq!(kraft(&lengths), 1 << 15, "{frequencies:?}");
                assert_eq!(
                    Some(size(&frequencies, &lengths)),
                    best_size(&frequencies, max_length, 1 << 15),
                    "{frequencies:?}, at most {max_length} bits"
                );
            }
        }
    }
}

#[test]
fn extreme_frequencies_reach_the_limit() {
    // Fibonacci numbers give the deepest tree.
    let mut frequencies = vec![1_u32, 1];
    for i in 2..40 {
        frequencies.push(frequencies[i - 1] + frequencies[i - 2]);
    }
    for max_length in [7, 15] {
        let lengths = huffman::code_lengths(&frequencies, max_length);
        assert_eq!(lengths.iter().max(), Some(&max_length));
        assert_eq!(kraft(&lengths), 1 << 15);
    }
    // As many symbols as the limit allows, and the largest frequencies.
    let lengths = huffman::code_lengths(&[u32::MAX; 128], 7);
    assert_eq!(lengths, [7; 128]);
}

#[test]
fn codes_with_few_symbols_are_completed() {
    for (frequencies, plain, completed) in [
        ([0, 0, 0], [0, 0, 0], [1, 1, 0]),
        ([5, 0, 0], [1, 0, 0], [1, 1, 0]),
        ([0, 0, 5], [0, 0, 1], [1, 0, 1]),
        ([0, 2, 5], [0, 1, 1], [0, 1, 1]),
    ] {
        let mut lengths = huffman::code_lengths(&frequencies, 15);
        assert_eq!(lengths, plain);
        huffman::complete(&mut lengths);
        assert_eq!(lengths, completed);
    }
}

#[test]
fn canonical_codes_match_the_example_of_rfc_1951() {
    let codes = huffman::canonical_codes(&[3, 3, 3, 3, 3, 2, 4, 4, 0]);
    let reversed = [0b010, 0b110, 0b001, 0b101, 0b011, 0b00, 0b0111, 0b1111, 0];
    assert_eq!(codes, reversed);
    // A full code of the longest length does not overflow.
    let codes = huffman::canonical_codes(&vec![15; 1 << 15]);
    assert_eq!(codes.iter().collect::<BTreeSet<_>>().len(), 1 << 15);
}

#[test]
fn logarithm_is_exact_on_powers_and_never_decreases() {
    for i in 0..32 {
        assert_eq!(cost::log2(1 << i), i << cost::LOG2_FRACTION_BITS);
    }
    let mut previous = 0;
    for x in (1..100_000).chain((100_000..u32::MAX - 9_999_991).step_by(9_999_991)) {
        let log = cost::log2(x);
        assert!(log >= previous, "{x}");
        previous = log;
    }
    let recorded = [3, 5, 7, 1000, 65535, u32::MAX].map(cost::log2);
    assert_eq!(recorded, [103872, 152169, 183982, 653117, 1048529, 2097105]);
}

#[test]
fn entropy_of_known_distributions() {
    let one = 1 << cost::LOG2_FRACTION_BITS;
    assert_eq!(cost::entropy(&[]), 0);
    assert_eq!(cost::entropy(&[0, 9, 0]), 0);
    assert_eq!(cost::entropy(&[8, 8]), 16 * one);
    assert_eq!(cost::entropy(&[4, 2, 1, 1]), 14 * one);
}

fn pool(threads: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap()
}

#[test]
fn results_keep_the_order_of_the_items() {
    let items: Vec<u64> = (0..50).collect();
    // The first items finish last.
    let slow = |&i: &u64| {
        thread::sleep(Duration::from_micros((50 - i) * 20));
        i * 3
    };
    let expected: Vec<u64> = items.iter().map(|i| i * 3).collect();
    for threads in [1, 2, 3, 8] {
        let results = pool(threads).install(|| parallel::map(&items, false, slow));
        assert_eq!(results, expected);
    }
    assert_eq!(parallel::map(&items, true, slow), expected);
}

#[test]
fn single_thread_stays_on_the_calling_thread() {
    let items = [0; 200];
    let threads = |single| {
        let caller = thread::current().id();
        let ids = parallel::map(&items, single, |_| {
            thread::sleep(Duration::from_micros(50));
            thread::current().id()
        });
        (ids.iter().all(|&id| id == caller), ids)
    };
    assert!(threads(true).0);
    assert!(pool(4).install(|| threads(true).0));
    // The check above can fail: in parallel, other threads do take part.
    assert!(!threads(false).0);
}

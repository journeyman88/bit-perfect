// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Every output decompresses to the input.

#![allow(clippy::default_numeric_fallback)]

use bit_perfect_conformance::bytes;
use bit_perfect_conformance::inflate::{self, Format};
use bit_perfect_core::Effort;
use bit_perfect_core::deflate::{DeflateOptions, deflate, zlib};

/// The lengths of the segments: 128 KiB up to effort 6, then 256 KiB.
const SEGMENTS: [usize; 2] = [128 << 10, 256 << 10];

fn options(effort: u8) -> DeflateOptions {
    DeflateOptions::default().with_effort(Effort::new(effort).unwrap())
}

/// The most bytes that incompressible data may take.
fn limit(length: usize) -> usize {
    length + 5 * length.div_ceil(65535) + 5 * length.div_ceil(SEGMENTS[0]) + 8
}

fn check(efforts: std::ops::RangeInclusive<u8>) {
    let samples = bytes::cases(&SEGMENTS)
        .into_iter()
        .chain(bytes::benchmark());
    for sample in samples {
        for effort in efforts.clone() {
            let name = format!("{} at effort {effort}", sample.name);
            let raw = deflate(&sample.data, &options(effort));
            inflate::check(&raw, Format::Deflate, &sample.data)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(raw.len() <= limit(sample.data.len()), "{name}: too long");

            let wrapped = zlib(&sample.data, &options(effort));
            inflate::check(&wrapped, Format::Zlib, &sample.data)
                .unwrap_or_else(|e| panic!("{name}, zlib: {e}"));
            assert_eq!(wrapped[..2], [0x78, 0x9c]);
            assert_eq!(
                wrapped[2..wrapped.len() - 4],
                raw,
                "{name}: not the same stream"
            );
        }
    }
}

#[test]
fn low_efforts() {
    check(0..=6);
}

#[test]
fn high_efforts() {
    check(7..=9);
}

#[test]
fn empty_input_is_one_fixed_block() {
    for effort in 0..=9 {
        assert_eq!(deflate(&[], &options(effort)), [3, 0]);
    }
}

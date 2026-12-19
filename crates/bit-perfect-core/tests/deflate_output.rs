// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The output is the recorded one, whatever the number of threads, and small.

#![allow(clippy::default_numeric_fallback)]

use std::io::Write;
use std::path::Path;

use bit_perfect_conformance::bytes;
use bit_perfect_conformance::golden::{self, Entries};
use bit_perfect_core::Effort;
use bit_perfect_core::deflate::{DeflateOptions, deflate, zlib};

fn options(effort: u8) -> DeflateOptions {
    DeflateOptions::default().with_effort(Effort::new(effort).unwrap())
}

#[test]
fn output_matches_the_recorded_hashes() {
    let mut entries = Entries::new();
    let samples = bytes::cases(&[128 << 10, 256 << 10]);
    for sample in samples.into_iter().chain(bytes::benchmark()) {
        for effort in 0..=9 {
            let stream = zlib(&sample.data, &options(effort));
            let name = format!("{}/e{effort}", sample.name);
            let previous = entries.insert(name, golden::fingerprint(&stream));
            assert!(previous.is_none(), "two samples have the same name");
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/deflate.txt");
    let failures = golden::check(&path, &entries, golden::update_requested());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn threads_do_not_change_the_output() {
    let data = [
        bytes::text(400_000),
        bytes::random(300_000),
        bytes::text(200_000),
    ]
    .concat();
    for effort in [0, 5, 9] {
        let expected = deflate(&data, &options(effort).with_single_thread(true));
        for threads in [1, 2, 3, 8] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            let actual = pool.install(|| deflate(&data, &options(effort)));
            assert!(actual == expected, "effort {effort}, {threads} threads");
        }
    }
}

/// Without matches into the segment before, every segment would contain the
/// random bytes again.
#[test]
fn matches_cross_the_segments() {
    let data = bytes::periodic(1 << 20, 30_000);
    for effort in 1..=9 {
        let length = deflate(&data, &options(effort)).len();
        assert!(length < 45_000, "effort {effort}: {length} bytes");
    }
}

#[test]
fn compression_targets() {
    let samples = bytes::benchmark();
    let total = |compress: &dyn Fn(&[u8]) -> usize| -> usize {
        samples.iter().map(|s| compress(&s.data)).sum()
    };
    let zlib = |level| {
        total(&|data| {
            let level = flate2::Compression::new(level);
            let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), level);
            encoder.write_all(data).unwrap();
            encoder.finish().unwrap().len()
        })
    };
    let [first, default, best] =
        [1, 5, 9].map(|effort| total(&|data| deflate(data, &options(effort)).len()));
    assert!(
        default <= zlib(6),
        "effort 5: {default}, zlib 6: {}",
        zlib(6)
    );
    assert!(best <= zlib(9), "effort 9: {best}, zlib 9: {}", zlib(9));
    assert!(
        default <= first && best <= default,
        "{first}, {default}, {best}"
    );
}

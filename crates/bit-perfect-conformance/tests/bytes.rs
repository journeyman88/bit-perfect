// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The data for the compressors is the same on every platform, and the check
//! of their output detects errors.

use std::path::Path;

use bit_perfect_conformance::bytes;
use bit_perfect_conformance::golden::{self, Entries};
use bit_perfect_conformance::inflate::{self, Format};

#[test]
fn data_matches_the_recorded_hashes() {
    let mut entries = Entries::new();
    for sample in bytes::cases(&[100_000])
        .into_iter()
        .chain(bytes::benchmark())
    {
        let previous = entries.insert(sample.name, golden::fingerprint(&sample.data));
        assert!(previous.is_none(), "two samples have the same name");
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/bytes.txt");
    let failures = golden::check(&path, &entries, golden::update_requested());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn wrong_streams_are_detected() {
    // Stored blocks: final flag, length, its complement, data.
    let good = [1, 2, 0, 253, 255, 10, 20];
    assert_eq!(inflate::check(&good, Format::Deflate, &[10, 20]), Ok(()));
    assert!(inflate::check(&good, Format::Deflate, &[10, 21]).is_err());
    assert!(inflate::check(&good, Format::Deflate, &[10]).is_err());
    assert!(inflate::check(&good, Format::Zlib, &[10, 20]).is_err());
    let trailing = [good.as_slice(), &[0]].concat();
    assert!(inflate::check(&trailing, Format::Deflate, &[10, 20]).is_err());
    let not_final = [0, 2, 0, 253, 255, 10, 20];
    assert!(inflate::check(&not_final, Format::Deflate, &[10, 20]).is_err());
}

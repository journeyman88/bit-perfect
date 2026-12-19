// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The test images are the same on every platform and cover what they must.

use std::collections::BTreeSet;
use std::path::Path;

use bit_perfect_conformance::golden::{self, Entries};
use bit_perfect_conformance::images::{self, SampleBuf};

#[test]
fn images_match_the_recorded_hashes() {
    let mut entries = Entries::new();
    for test in images::all() {
        let bytes: Vec<u8> = match &test.image.samples {
            SampleBuf::U8(samples) => samples.clone(),
            SampleBuf::U16(samples) => samples.iter().flat_map(|v| v.to_le_bytes()).collect(),
        };
        let previous = entries.insert(test.name, golden::fingerprint(&bytes));
        assert!(previous.is_none(), "two images have the same name");
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/images.txt");
    let failures = golden::check(&path, &entries, golden::update_requested());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn images_cover_the_cases() {
    let all = images::all();
    let kinds: BTreeSet<(u8, bool)> = all
        .iter()
        .map(|t| {
            let wide = matches!(t.image.samples, SampleBuf::U16(_));
            (t.image.layout.channels(), wide)
        })
        .collect();
    assert_eq!(kinds.len(), 8, "every layout with every depth");

    let has = |f: &dyn Fn(&images::Image) -> bool| all.iter().any(|t| f(&t.image));
    assert!(has(&|i| (i.width, i.height) == (1, 1)));
    assert!(has(&|i| i.width == 1 && i.height > 1));
    assert!(has(&|i| i.width > 1 && i.height == 1));
    assert!(has(
        &|i| matches!(i.samples, SampleBuf::U16(_)) && i.fits_8_bits()
    ));
    assert!(has(&|i| !i.fits_8_bits()));

    let colors = |i: &images::Image| i.rgba16().into_iter().collect::<BTreeSet<_>>();
    assert!(has(&|i| i.width > 1 && colors(i).len() == 1));
    assert!(has(&|i| colors(i).len() == 2));
    assert!(has(&|i| colors(i).len() > 256));
    // Different colors under fully transparent pixels.
    assert!(has(&|i| colors(i).iter().filter(|c| c[3] == 0).count() > 1));
    assert!(has(&|i| colors(i)
        .iter()
        .any(|c| ![0, 65535].contains(&c[3]))));
}

#[test]
fn benchmark_images_are_distinct() {
    let images = images::benchmark();
    let names: BTreeSet<_> = images.iter().map(|(name, _)| name).collect();
    assert_eq!(names.len(), images.len());
    for (name, image) in &images {
        let colors: BTreeSet<_> = image.rgba16().into_iter().collect();
        assert!(colors.len() > 1, "{name}");
    }
}

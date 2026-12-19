// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The calls to libpng give back every test image, and report errors.

use bit_perfect_conformance::{images, libpng};

#[test]
fn images_survive_a_round_trip() {
    for test in images::all() {
        let file = libpng::encode(&test.image, 6).unwrap();
        assert_eq!(
            libpng::decode(&file).as_ref(),
            Ok(&test.image),
            "{}",
            test.name
        );
    }
}

#[test]
fn defects_are_reported() {
    let (_, image) = &images::benchmark()[0];
    let file = libpng::encode(image, 1).unwrap();
    for length in [0, 7, 20, file.len() / 2, file.len() - 1] {
        assert!(libpng::decode(&file[..length]).is_err(), "{length} bytes");
    }
    let mut damaged = file.clone();
    damaged[file.len() / 2] ^= 1;
    assert!(libpng::decode(&damaged).is_err());
    let longer = [file.as_slice(), &[0]].concat();
    assert!(libpng::decode(&longer).is_err());
}

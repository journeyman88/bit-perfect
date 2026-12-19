// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The calls to libwebp and the decoder of VP8L give back every test image.

use bit_perfect_conformance::images::{self, Image};
use bit_perfect_conformance::{libwebp, vp8l};

fn check(name: &str, image: &Image, level: u8) {
    let file = libwebp::encode(image, level).unwrap();
    let decoded = libwebp::decode(&file).unwrap();
    assert_eq!((decoded.width, decoded.height), (image.width, image.height));
    assert!(decoded.rgba16() == image.rgba16(), "{name} at {level}");

    let chunks = vp8l::chunks(&file).unwrap();
    let [(chunk, data)] = chunks.as_slice() else {
        panic!("one chunk was expected");
    };
    assert_eq!(chunk, "VP8L");
    let decoded = vp8l::decode(data).unwrap_or_else(|e| panic!("{name} at {level}: {e}"));
    let expected = image.rgba16();
    let actual: Vec<[u16; 4]> = decoded
        .pixels
        .iter()
        .map(|p| p.map(|v| u16::from(v) * 257))
        .collect();
    assert!(
        actual == expected,
        "{name} at {level}, with the simple decoder"
    );
}

#[test]
fn images_survive_a_round_trip() {
    for test in images::all() {
        if test.image.fits_8_bits() {
            for level in [0, 6, 9] {
                check(&test.name, &test.image, level);
            }
        } else {
            assert!(libwebp::encode(&test.image, 6).is_err());
        }
    }
}

#[test]
fn larger_images_survive_a_round_trip() {
    for (name, image) in images::benchmark() {
        if image.fits_8_bits() {
            for level in 0..=9 {
                check(name, &image, level);
            }
        }
    }
}

#[test]
fn defects_are_reported() {
    let (_, image) = &images::benchmark()[0];
    let file = libwebp::encode(image, 1).unwrap();
    for length in [0, 7, 20, file.len() / 2, file.len() - 2] {
        assert!(libwebp::decode(&file[..length]).is_err(), "{length} bytes");
        assert!(vp8l::chunks(&file[..length]).is_err(), "{length} bytes");
    }
    let longer = [file.as_slice(), &[0]].concat();
    assert!(libwebp::decode(&longer).is_err());
    let payload = vp8l::chunks(&file).unwrap()[0].1;
    assert!(vp8l::decode(&[payload, &[0, 0]].concat()).is_err());
    assert!(vp8l::decode(&payload[..payload.len() / 2]).is_err());
    assert_eq!(libwebp::chunk(&file, c"EXIF"), Ok(None));
}

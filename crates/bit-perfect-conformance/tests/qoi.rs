// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The calls to the reference implementation of QOI, and the reader of
//! chunks.

use bit_perfect_conformance::qoi_chunks::{self, Chunk, END};
use bit_perfect_conformance::{images, qoi};

#[test]
fn images_survive_a_round_trip() {
    let mut checked = 0;
    for test in images::all() {
        let Some(image) = qoi::prepare(&test.image) else {
            continue;
        };
        let file = qoi::encode(&image).unwrap();
        assert_eq!(qoi::decode(&file).unwrap(), image, "{}", test.name);
        let read = qoi_chunks::read(&file).unwrap_or_else(|e| panic!("{}: {e}", test.name));
        let pixels = read.pixels.iter().map(|p| p.map(|v| u16::from(v) * 257));
        assert!(pixels.eq(image.rgba16()), "{}", test.name);
        assert_eq!(
            read.payload.len(),
            read.chunks.iter().map(|c| c.size()).sum::<usize>()
        );
        checked += 1;
    }
    assert!(checked > 50);
}

/// A file of one row with these chunks.
fn file(width: u32, payload: &[u8]) -> Vec<u8> {
    let header = [
        &b"qoif"[..],
        &width.to_be_bytes(),
        &[0, 0, 0, 1],
        &[4, 0],
        payload,
        &END,
    ];
    header.concat()
}

#[test]
fn chunks_are_read_as_the_specification_says() {
    let bytes = [
        0xc1, 0xfe, 1, 2, 3, 0xff, 9, 8, 7, 6, 0x40, 0x7f, 0x80, 0x00, 0xbf, 0xff, 0x00,
    ];
    let file = file(9, &bytes);
    let read = qoi_chunks::read(&file).unwrap();
    assert_eq!(
        read.chunks,
        [
            Chunk::Run(2),
            Chunk::Rgb(1, 2, 3),
            Chunk::Rgba([9, 8, 7, 6]),
            Chunk::Diff(-2, -2, -2),
            Chunk::Diff(1, 1, 1),
            Chunk::Luma(-32, -8, -8),
            Chunk::Luma(31, 7, 7),
            Chunk::Index(0),
        ]
    );
    assert_eq!(
        read.pixels,
        [
            [0, 0, 0, 255],
            [0, 0, 0, 255],
            [1, 2, 3, 255],
            [9, 8, 7, 6],
            [7, 6, 5, 6],
            [8, 7, 6, 6],
            [224, 231, 222, 6],
            [6, 6, 4, 6],
            [0, 0, 0, 0],
        ]
    );
    assert_eq!(read.payload, bytes);
}

#[test]
fn defects_are_reported() {
    let good = file(3, &[0xfe, 1, 2, 3, 0xc1]);
    qoi_chunks::read(&good).unwrap();
    for length in [0, 13, 14, good.len() - 1] {
        assert!(qoi_chunks::read(&good[..length]).is_err(), "{length}");
    }
    for (what, width, payload) in [
        ("cut", 4, &[0xfe, 1, 2, 3, 0xc1][..]),
        ("too many pixels", 2, &[0xfe, 1, 2, 3, 0xc1]),
        ("too much data", 3, &[0xfe, 1, 2, 3, 0xc1, 0xc0]),
        ("equal indices", 2, &[0, 0]),
        ("not the position", 1, &[5]),
        // Opaque black after a run, at its position.
        ("uncertain", 3, &[0xc0, 0x7f, 53]),
    ] {
        assert!(qoi_chunks::read(&file(width, payload)).is_err(), "{what}");
    }
    // Known to every decoder if another chunk has given it.
    qoi_chunks::read(&file(4, &[0xc0, 0x7f, 0x55, 53])).unwrap();
}

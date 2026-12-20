// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks that every encoder must pass, and the comparison with the
//! reference implementation.

mod common;

use std::path::Path;

use bit_perfect_conformance::images::{self, Image};
use bit_perfect_conformance::kit::{Codec, Read, assert_conforms};
use bit_perfect_conformance::{qoi, qoi_chunks};
use bit_perfect_core::PayloadColor;
use bit_perfect_qoi::QoiEncoder;
use common::{decoders, encode};

#[test]
fn qoi_conforms() {
    let decoders = decoders();
    let decoders: Vec<(&str, Read<Image>)> = decoders
        .iter()
        .map(|(n, d)| (*n, d as Read<Image>))
        .collect();
    let codec = Codec {
        encoder: &QoiEncoder::new(),
        max_bit_depth: 8,
        decoders: &decoders,
        extract_payload: &|file| Ok(qoi_chunks::read(file)?.payload.to_vec()),
        wrap_payload: &|payload| {
            let layout = &payload.layout;
            let channels = match layout.color {
                PayloadColor::Rgb { transparent: None } => 3,
                PayloadColor::Rgba => 4,
                _ => return Err("unexpected layout".into()),
            };
            let parts = [
                &b"qoif"[..],
                &layout.width.to_be_bytes(),
                &layout.height.to_be_bytes(),
                &[channels, 0],
                &payload.data,
                &qoi_chunks::END,
            ];
            Ok(parts.concat())
        },
        palette: None,
    };
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/qoi.txt");
    assert_conforms(&codec, &golden);
}

#[test]
fn files_are_those_of_the_reference() {
    let all = images::all()
        .into_iter()
        .map(|test| (test.name, test.image));
    let benchmark = images::benchmark().into_iter();
    let mut compared = 0_u32;
    for (name, image) in all.chain(benchmark.map(|(name, image)| (name.to_owned(), image))) {
        if let Some(prepared) = qoi::prepare(&image) {
            let expected = qoi::encode(&prepared).unwrap();
            assert!(encode(&image) == expected, "{name}");
            compared += 1;
        }
    }
    assert!(compared > 50_u32);
}

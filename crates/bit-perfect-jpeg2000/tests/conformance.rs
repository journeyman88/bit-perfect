// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks that every encoder must pass.

mod common;

use std::path::Path;

use bit_perfect_conformance::kit::{Codec, PaletteSetting, assert_conforms};
use bit_perfect_conformance::{jpeg2000, openjpeg};
use bit_perfect_jpeg2000::Jpeg2000Encoder;

#[test]
fn jpeg2000_conforms() {
    let codec = Codec {
        encoder: &Jpeg2000Encoder::new(),
        max_bit_depth: 16,
        decoders: &[
            ("OpenJPEG", &openjpeg::decode),
            ("jpeg2000-decoder", &jpeg2000::decode),
            ("standard", &common::decode_strictly),
        ],
        extract_payload: &common::payload,
        wrap_payload: &|payload| Ok(common::wrap(payload)),
        palette: Some(PaletteSetting {
            encoder: &|palette| Box::new(Jpeg2000Encoder::new().with_palette(palette)),
            read: &common::palette,
        }),
    };
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/jpeg2000.txt");
    assert_conforms(&codec, &golden);
}

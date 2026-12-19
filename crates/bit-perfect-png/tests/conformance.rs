// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks that every encoder must pass.

mod common;

use std::path::Path;

use bit_perfect_conformance::kit::{Codec, PaletteSetting, assert_conforms};
use bit_perfect_conformance::libpng;
use bit_perfect_png::PngEncoder;

#[test]
fn png_conforms() {
    let codec = Codec {
        encoder: &PngEncoder::new(),
        max_bit_depth: 16,
        decoders: &[
            ("libpng", &libpng::decode),
            ("png", &common::decode_with_png),
            ("lodepng", &common::decode_with_lodepng),
        ],
        extract_payload: &common::payload,
        wrap_payload: &|payload| Ok(common::wrap(payload)),
        palette: Some(PaletteSetting {
            encoder: &|palette| Box::new(PngEncoder::new().with_palette(palette)),
            read: &common::palette,
        }),
    };
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/png.txt");
    assert_conforms(&codec, &golden);
}

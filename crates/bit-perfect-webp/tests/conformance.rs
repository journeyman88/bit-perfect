// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks that every encoder must pass.

mod common;

use std::path::Path;

use bit_perfect_conformance::kit::{Codec, PaletteSetting, assert_conforms};
use bit_perfect_conformance::libwebp;
use bit_perfect_webp::WebpEncoder;

#[test]
fn webp_conforms() {
    let codec = Codec {
        encoder: &WebpEncoder::new(),
        max_bit_depth: 8,
        decoders: &[
            ("libwebp", &libwebp::decode),
            ("image-webp", &common::decode_with_image_webp),
            ("RFC", &common::decode_from_rfc),
        ],
        extract_payload: &common::payload,
        wrap_payload: &|payload| Ok(common::wrap(&payload.data)),
        palette: Some(PaletteSetting {
            encoder: &|palette| Box::new(WebpEncoder::new().with_palette(palette)),
            read: &common::palette,
        }),
    };
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/webp.txt");
    assert_conforms(&codec, &golden);
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The sizes promised by the specification, on the benchmark images.

mod common;

use bit_perfect_conformance::images::{self, Image};
use bit_perfect_conformance::libwebp;
use bit_perfect_core::{Effort, EncodeOptions, ImageEncoder, Metadata};
use bit_perfect_png::PngEncoder;
use bit_perfect_webp::WebpEncoder;

#[test]
fn compression_targets() {
    let mut images = images::benchmark();
    images.retain(|(_, image)| image.fits_8_bits());
    assert!(images.len() > 4);
    let total = |encode: &dyn Fn(&Image) -> Vec<u8>| -> usize {
        images.iter().map(|(_, image)| encode(image).len()).sum()
    };
    let with = |encoder: &dyn ImageEncoder, effort: u8| {
        let options = EncodeOptions::default().with_effort(Effort::new(effort).unwrap());
        total(&|image| {
            let file = encoder.encode(image.view(), &Metadata::default(), &options);
            file.unwrap()
        })
    };
    let [first, default, best] = [1, 5, 9].map(|effort| with(&WebpEncoder::new(), effort));
    assert!(
        default <= first && best <= default,
        "{first}, {default}, {best}"
    );
    for (ours, level) in [(default, 6), (best, 9)] {
        let libwebp = total(&|image| libwebp::encode(image, level).unwrap());
        assert!(ours <= libwebp, "{ours}, libwebp {level}: {libwebp}");
    }
    let png = with(&PngEncoder::new(), 9);
    assert!(default <= png, "{default}, PNG: {png}");
}

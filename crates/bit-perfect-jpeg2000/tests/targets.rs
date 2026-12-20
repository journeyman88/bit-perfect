// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The sizes promised by the specification, on the benchmark images.

#![allow(clippy::default_numeric_fallback)]

use bit_perfect_conformance::images::{self, Image};
use bit_perfect_conformance::openjpeg::{self, Settings};
use bit_perfect_core::{Effort, EncodeOptions, ImageEncoder, Metadata};
use bit_perfect_jpeg2000::Jpeg2000Encoder;

#[test]
fn compression_targets() {
    let images = images::benchmark();
    let total = |size: &dyn Fn(&Image) -> usize| -> usize {
        images.iter().map(|(_, image)| size(image)).sum()
    };
    let [first, default, best] = [1, 5, 9].map(|effort| {
        let options = EncodeOptions::default().with_effort(Effort::new(effort).unwrap());
        total(&|image| {
            let encoder = Jpeg2000Encoder::new();
            let file = encoder.encode(image.view(), &Metadata::default(), &options);
            file.unwrap().len()
        })
    });
    assert!(
        default <= first && best <= default,
        "{first}, {default}, {best}"
    );
    let openjpeg = |image: &Image, levels, color_transform| {
        let settings = Settings {
            levels,
            color_transform,
            ..Settings::default()
        };
        openjpeg::encode(image, &settings).unwrap().len()
    };
    let usual = total(&|image| openjpeg(image, 5, true));
    assert!(default <= usual, "{default}, OpenJPEG: {usual}");
    let chosen = total(&|image| {
        let ways = [0, 1, 2, 5]
            .into_iter()
            .flat_map(|l| [(l, true), (l, false)]);
        let sizes = ways.map(|(levels, transform)| openjpeg(image, levels, transform));
        sizes.min().unwrap()
    });
    assert!(best <= chosen, "{best}, the best of OpenJPEG: {chosen}");
}

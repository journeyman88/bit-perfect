// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The sizes promised by the specification, on the benchmark images.

mod common;

use bit_perfect_conformance::images::{self, Image, SampleBuf};
use bit_perfect_core::{ChannelLayout, Effort, EncodeOptions, ImageEncoder, Metadata};
use bit_perfect_png::PngEncoder;

fn with_png(image: &Image) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, image.width, image.height);
    encoder.set_color(match image.layout {
        ChannelLayout::Gray => png::ColorType::Grayscale,
        ChannelLayout::GrayAlpha => png::ColorType::GrayscaleAlpha,
        ChannelLayout::Rgb => png::ColorType::Rgb,
        ChannelLayout::Rgba => png::ColorType::Rgba,
    });
    let data = match &image.samples {
        SampleBuf::U8(samples) => samples.clone(),
        SampleBuf::U16(samples) => {
            encoder.set_depth(png::BitDepth::Sixteen);
            samples.iter().flat_map(|v| v.to_be_bytes()).collect()
        }
    };
    if matches!(image.samples, SampleBuf::U8(_)) {
        encoder.set_depth(png::BitDepth::Eight);
    }
    encoder.set_deflate_compression(png::DeflateCompression::Level(9));
    encoder.set_filter(png::Filter::Adaptive);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn compression_targets() {
    let images = images::benchmark();
    let total = |encode: &dyn Fn(&Image) -> Vec<u8>| -> usize {
        let sizes = images.iter().map(|(name, image)| {
            let file = encode(image);
            let decoded = common::decode_with_png(&file).unwrap();
            assert!(decoded.rgba16() == image.rgba16(), "{name}");
            file.len()
        });
        sizes.sum()
    };
    let [first, default, best] = [1, 5, 9].map(|effort| {
        let options = EncodeOptions::default().with_effort(Effort::new(effort).unwrap());
        total(&|image| {
            let file = PngEncoder::new().encode(image.view(), &Metadata::default(), &options);
            file.unwrap()
        })
    });
    let png = total(&with_png);
    assert!(default <= png, "effort 5: {default}, png: {png}");
    assert!(
        default <= first && best <= default,
        "{first}, {default}, {best}"
    );
}

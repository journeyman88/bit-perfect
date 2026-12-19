// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

#![allow(dead_code)]

use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::{qoi as reference, qoi_chunks};
use bit_perfect_core::{ChannelLayout, EncodeOptions, ImageEncoder, Metadata};
use bit_perfect_qoi::QoiEncoder;

pub fn decode_with_crate(file: &[u8]) -> Result<Image, String> {
    let (header, samples) = qoi::decode_to_vec(file).map_err(|e| e.to_string())?;
    Ok(Image {
        width: header.width,
        height: header.height,
        layout: match header.channels {
            qoi::Channels::Rgb => ChannelLayout::Rgb,
            qoi::Channels::Rgba => ChannelLayout::Rgba,
        },
        samples: SampleBuf::U8(samples),
    })
}

/// Encodes with the default options, and checks the file with two decoders
/// and with the reader of chunks.
pub fn encode(image: &Image) -> Vec<u8> {
    let file = QoiEncoder::new()
        .encode(
            image.view(),
            &Metadata::default(),
            &EncodeOptions::default(),
        )
        .unwrap();
    check(&file, image);
    file
}

pub fn check(file: &[u8], image: &Image) {
    for decoded in [reference::decode(file), decode_with_crate(file)] {
        let decoded = decoded.unwrap();
        assert_eq!((decoded.width, decoded.height), (image.width, image.height));
        assert!(decoded.rgba16() == image.rgba16());
    }
    qoi_chunks::read(file).unwrap();
}

/// An image of one row.
pub fn row(pixels: &[[u8; 4]]) -> Image {
    Image {
        width: u32::try_from(pixels.len()).unwrap(),
        height: 1,
        layout: ChannelLayout::Rgba,
        samples: SampleBuf::U8(pixels.concat()),
    }
}

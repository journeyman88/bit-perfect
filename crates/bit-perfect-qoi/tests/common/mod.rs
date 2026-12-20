// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

#![allow(dead_code)]

use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::{qoi as reference, qoi_chunks};
use bit_perfect_core::{ChannelLayout, EncodeOptions, ImageEncoder, Metadata};
use bit_perfect_qoi::QoiEncoder;

type Decoder = fn(&[u8]) -> Result<Image, String>;

/// The decoders that read every file. The crate `qoi` 0.4.1 is left out on
/// big-endian machines: it computes the positions in the table of colors from
/// `u32::from_ne_bytes`, so there it finds the wrong colors, in files that are
/// valid and identical to those of the other machines.
pub fn decoders() -> Vec<(&'static str, Decoder)> {
    let mut decoders: Vec<(&'static str, Decoder)> = vec![("qoi.h", reference::decode)];
    if cfg!(target_endian = "little") {
        decoders.push(("qoi", decode_with_crate));
    }
    decoders
}

fn decode_with_crate(file: &[u8]) -> Result<Image, String> {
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

/// Encodes with the default options, and checks the file with the decoders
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
    for (name, decode) in decoders() {
        let decoded = decode(file).unwrap();
        assert_eq!((decoded.width, decoded.height), (image.width, image.height));
        assert!(decoded.rgba16() == image.rgba16(), "{name}");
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

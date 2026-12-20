// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Header, layouts, settings, limits and errors.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::{self, Image, SampleBuf};
use bit_perfect_conformance::qoi_chunks;
use bit_perfect_core::{
    ChannelLayout, Effort, EncodeError, EncodeOptions, ImageEncoder, Metadata, MetadataKind,
    PayloadColor, Preset,
};
use bit_perfect_qoi::{ColorSpace, QoiEncoder};
use common::{check, encode};

fn image(layout: ChannelLayout, pixel: impl Fn(u8) -> Vec<u8>) -> Image {
    Image {
        width: 20,
        height: 10,
        layout,
        samples: SampleBuf::U8((0..200).flat_map(pixel).collect()),
    }
}

#[test]
fn format() {
    let format = QoiEncoder::new().format();
    assert_eq!((format.name, format.extension), ("QOI", "qoi"));
    assert_eq!(format.media_type, "image/qoi");
    assert_eq!((format.max_width, format.max_height), (u32::MAX, u32::MAX));
}

#[test]
fn header_and_layout() {
    for (image, is_opaque) in [
        (image(ChannelLayout::Gray, |i| vec![i]), true),
        (image(ChannelLayout::GrayAlpha, |i| vec![i, 255]), true),
        (
            image(ChannelLayout::GrayAlpha, |i| vec![i, i.max(198) + 56]),
            false,
        ),
        (image(ChannelLayout::Rgb, |i| vec![i, 3, i / 2]), true),
        (image(ChannelLayout::Rgba, |i| vec![i, 3, i / 2, 255]), true),
        // Only the last pixel is transparent.
        (
            image(ChannelLayout::Rgba, |i| vec![1, 2, 3, 255 - i / 199]),
            false,
        ),
    ] {
        let file = encode(&image);
        let read = qoi_chunks::read(&file).unwrap();
        assert_eq!((read.width, read.height), (20, 10));
        assert_eq!(read.channels, if is_opaque { 3 } else { 4 });
        assert_eq!(read.color_space, 0);
        let payload = QoiEncoder::new()
            .encode_payload(image.view(), &EncodeOptions::default())
            .unwrap();
        assert_eq!(payload.data, read.payload);
        assert_eq!(payload.layout.bit_depth, 8);
        let color = if is_opaque {
            PayloadColor::Rgb { transparent: None }
        } else {
            PayloadColor::Rgba
        };
        assert_eq!(payload.layout.color, color);
    }
}

#[test]
fn only_one_byte_declares_the_color_space() {
    let image = image(ChannelLayout::Rgb, |i| vec![i, 3, i / 2]);
    let with = |color_space| {
        let encoder = QoiEncoder::new().with_color_space(color_space);
        let file = encoder
            .encode(
                image.view(),
                &Metadata::default(),
                &EncodeOptions::default(),
            )
            .unwrap();
        check(&file, &image);
        file
    };
    let mut expected = encode(&image);
    assert_eq!(with(ColorSpace::Srgb), expected);
    expected[13] = 1;
    assert_eq!(with(ColorSpace::Linear), expected);
}

#[test]
fn samples_of_16_bits() {
    let eight = image(ChannelLayout::Rgba, |i| vec![i, i / 3, 3, 255 - i]);
    let SampleBuf::U8(samples) = &eight.samples else {
        unreachable!()
    };
    let mut wide: Vec<u16> = samples.iter().map(|&v| u16::from(v) * 257).collect();
    let sixteen = |samples: &[u16]| Image {
        samples: SampleBuf::U16(samples.to_vec()),
        ..eight.clone()
    };
    assert_eq!(encode(&sixteen(&wide)), encode(&eight));
    // One sample, the first or the last.
    for place in [0, wide.len() - 1] {
        wide[place] ^= 1;
        let image = sixteen(&wide);
        let result = QoiEncoder::new().encode_payload(image.view(), &EncodeOptions::default());
        assert!(matches!(
            result,
            Err(EncodeError::UnsupportedBitDepth {
                bit_depth: 16,
                max_bit_depth: 8
            })
        ));
        wide[place] ^= 1;
    }
}

#[test]
fn metadata_is_refused() {
    let image = image(ChannelLayout::Gray, |i| vec![i]);
    let empty = Metadata::default();
    for (metadata, expected) in [
        (empty.with_icc_profile(b"x"), MetadataKind::IccProfile),
        (empty.with_exif(b"II*\0"), MetadataKind::Exif),
        (empty.with_xmp(b""), MetadataKind::Xmp),
    ] {
        match QoiEncoder::new().encode(image.view(), &metadata, &EncodeOptions::default()) {
            Err(EncodeError::UnsupportedMetadata { kind, .. }) => assert_eq!(kind, expected),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn options_do_not_change_the_file() {
    let (_, image) = &images::benchmark()[0];
    let expected = encode(image);
    for effort in 0..=9 {
        for preset in [
            Preset::Generic,
            Preset::Photo,
            Preset::Picture,
            Preset::Graphics,
        ] {
            let options = EncodeOptions::default()
                .with_effort(Effort::new(effort).unwrap())
                .with_preset(preset);
            let file = QoiEncoder::new().encode(image.view(), &Metadata::default(), &options);
            assert!(file.unwrap() == expected);
        }
    }
}

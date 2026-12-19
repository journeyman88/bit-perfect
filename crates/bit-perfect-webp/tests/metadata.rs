// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Metadata and the extended format.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::Image;
use bit_perfect_conformance::libwebp;
use bit_perfect_core::{
    ChannelLayout, EncodeError, EncodeOptions, ImageEncoder, Metadata, MetadataKind,
};
use bit_perfect_webp::WebpEncoder;
use common::{byte, chunk, image, image_webp, names, payload, rgba};

const EXIF: &[u8] = b"MM\0*\0\0\0\x08\0\0\0\0\0\0";
const XMP: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>caffè</x:xmpmeta>";

/// A display profile with only a copyright text: no reader
/// checks more.
fn profile(space: &[u8; 4]) -> Vec<u8> {
    let text: Vec<u8> = (0..120_u8)
        .map(|i| b' ' + i.wrapping_mul(37) % 95)
        .collect();
    let mut profile = vec![0; 128];
    profile[8] = 4;
    profile[12..16].copy_from_slice(b"mntr");
    profile[16..20].copy_from_slice(space);
    profile[20..24].copy_from_slice(b"XYZ ");
    profile[36..40].copy_from_slice(b"acsp");
    // The D50 white, as every profile must have.
    for (i, value) in [0xf6d6_u32, 0x1_0000, 0xd32d].into_iter().enumerate() {
        profile[68 + 4 * i..72 + 4 * i].copy_from_slice(&value.to_be_bytes());
    }
    // One tag: its name, position and length, and then its content.
    let length = u32::try_from(8 + text.len()).unwrap();
    profile.extend(1_u32.to_be_bytes());
    profile.extend(b"cprt");
    profile.extend(144_u32.to_be_bytes());
    profile.extend(length.to_be_bytes());
    profile.extend(b"text\0\0\0\0");
    profile.extend(text);
    let total = u32::try_from(profile.len()).unwrap();
    profile[..4].copy_from_slice(&total.to_be_bytes());
    profile
}

fn colors() -> Image {
    rgba(40, 30, |x, y| [byte(x * 6), byte(y * 8), byte(x + y), 255])
}

fn transparent() -> Image {
    rgba(300, 2, |x, y| [byte(x), byte(y), 0, byte(x * 3)])
}

fn encode(image: &Image, metadata: &Metadata<'_>) -> Result<Vec<u8>, EncodeError> {
    let options = EncodeOptions::default();
    common::encode_with(&WebpEncoder::new(), image, metadata, &options)
}

/// The kind of metadata that an error names.
fn refused(result: Result<Vec<u8>, EncodeError>) -> MetadataKind {
    match result {
        Err(EncodeError::UnsupportedMetadata { kind, .. }) => kind,
        other => panic!("{other:?}"),
    }
}

/// What libwebp and `image-webp` read, which must be the same.
fn read(file: &[u8]) -> [Option<Vec<u8>>; 3] {
    let found = [c"ICCP", c"EXIF", c"XMP "].map(|name| libwebp::chunk(file, name).unwrap());
    let mut decoder = image_webp(file).unwrap();
    let others = [
        decoder.icc_profile().unwrap(),
        decoder.exif_metadata().unwrap(),
        decoder.xmp_metadata().unwrap(),
    ];
    assert_eq!(found, others);
    found
}

#[test]
fn readers_get_the_same_metadata() {
    let icc = profile(b"RGB ");
    let (icc, exif, xmp) = (&icc[..], EXIF, XMP.as_bytes());
    for (image, alpha) in [(colors(), 0), (transparent(), 0x10)] {
        for chosen in 0..8_u8 {
            let has = |bit: u8| chosen >> bit & 1 == 1;
            let mut metadata = Metadata::default();
            let (mut expected, mut flags) = (Vec::new(), alpha);
            if has(0) {
                metadata = metadata.with_icc_profile(icc);
                expected.push("ICCP");
                flags |= 0x20;
            }
            expected.push("VP8L");
            if has(1) {
                metadata = metadata.with_exif(exif);
                expected.push("EXIF");
                flags |= 0x08;
            }
            if has(2) {
                metadata = metadata.with_xmp(xmp);
                expected.push("XMP ");
                flags |= 0x04;
            }
            let file = encode(&image, &metadata).unwrap();
            if chosen > 0 {
                expected.insert(0, "VP8X");
                let header = chunk(&file, "VP8X").unwrap();
                let width = u32::from_le_bytes([header[4], header[5], header[6], 0]);
                let height = u32::from_le_bytes([header[7], header[8], header[9], 0]);
                assert_eq!(header[..4], [flags, 0, 0, 0]);
                assert_eq!((width + 1, height + 1), (image.width, image.height));
                assert_eq!(header.len(), 10);
            }
            assert_eq!(names(&file), expected);
            let data = [(0, icc), (1, exif), (2, xmp)];
            let expected = data.map(|(bit, data)| has(bit).then(|| data.to_vec()));
            assert_eq!(read(&file), expected);
        }
    }
}

#[test]
fn odd_lengths_are_padded() {
    for extra in [&b""[..], b"x", b"xy", b"xyz"] {
        let exif = [b"II*\0", extra].concat();
        let metadata = Metadata::default().with_exif(&exif).with_xmp(extra);
        let file = encode(&colors(), &metadata).unwrap();
        // Also checks that the padding is zero.
        assert_eq!(chunk(&file, "EXIF").unwrap(), exif);
        assert_eq!(chunk(&file, "XMP ").unwrap(), extra);
        assert_eq!(libwebp::chunk(&file, c"EXIF").unwrap(), Some(exif));
        assert_eq!(file.len() % 2, 0);
    }
}

#[test]
fn gray_profiles_need_gray_pixels() {
    let gray = profile(b"GRAY");
    let metadata = Metadata::default().with_icc_profile(&gray);
    let size = (30, 20);
    let value = |x: u32, y: u32| byte(x * 5 + y);
    for image in [
        image(size, ChannelLayout::Gray, |x, y| vec![value(x, y)]),
        image(size, ChannelLayout::GrayAlpha, |x, y| {
            vec![value(x, y), byte(x)]
        }),
        image(size, ChannelLayout::Rgb, |x, y| vec![value(x, y); 3]),
        rgba(30, 20, |x, y| {
            [value(x, y), value(x, y), value(x, y), byte(y)]
        }),
    ] {
        let file = encode(&image, &metadata).unwrap();
        assert_eq!(read(&file)[0].as_deref(), Some(&gray[..]));
        let plain = encode(&image, &Metadata::default()).unwrap();
        assert_eq!(payload(&file), payload(&plain));
    }
    // Only the last pixel has a color.
    let one = rgba(30, 20, |x, y| [7, 7, 7 + byte((x * y) / (29 * 19)), 255]);
    let result = encode(&one, &metadata);
    let message = result.as_ref().unwrap_err().to_string();
    assert!(message.contains("gray"), "{message}");
    assert_eq!(refused(result), MetadataKind::IccProfile);
}

#[test]
fn invalid_metadata_is_refused() {
    let good = profile(b"RGB ");
    let mut wrong_length = good.clone();
    wrong_length.push(0);
    let mut wrong_signature = good.clone();
    wrong_signature[36] = b'x';
    let cmyk = profile(b"CMYK");
    for bad in [
        &[][..],
        &good[..131],
        &wrong_length,
        &wrong_signature,
        &cmyk,
    ] {
        let result = encode(&colors(), &Metadata::default().with_icc_profile(bad));
        assert_eq!(refused(result), MetadataKind::IccProfile);
    }
    for bad in [&b""[..], b"Exif\0\0MM\0*", b"II\0*", b"MM*\0"] {
        let result = encode(&colors(), &Metadata::default().with_exif(bad));
        assert_eq!(refused(result), MetadataKind::Exif);
    }
    let result = encode(&colors(), &Metadata::default().with_xmp(b"a\xffb"));
    assert_eq!(refused(result), MetadataKind::Xmp);
}

#[test]
fn the_payload_does_not_change() {
    let icc = profile(b"RGB ");
    let metadata = Metadata::default()
        .with_icc_profile(&icc)
        .with_exif(EXIF)
        .with_xmp(XMP.as_bytes());
    let options = EncodeOptions::default();
    for image in [colors(), transparent()] {
        let expected = WebpEncoder::new()
            .encode_payload(image.view(), &options)
            .unwrap();
        let file = encode(&image, &metadata).unwrap();
        assert_eq!(payload(&file).unwrap(), expected.data);
    }
}

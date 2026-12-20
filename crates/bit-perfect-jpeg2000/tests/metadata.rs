// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Metadata and the boxes that contain it.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::Image;
use bit_perfect_conformance::j2k::Color;
use bit_perfect_conformance::openjpeg;
use bit_perfect_core::{
    ChannelLayout, EncodeError, EncodeOptions, Metadata, MetadataKind, Palette,
};
use bit_perfect_jpeg2000::Jpeg2000Encoder;
use common::{byte, container, image, image16, noise, payload};

const EXIF: &[u8] = b"MM\0*\0\0\0\x08\0\0\0\0\0\0";
const XMP: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>caffè</x:xmpmeta>";
const XMP_ID: [u8; 16] = [
    0xbe, 0x7a, 0xcf, 0xcb, 0x97, 0xa9, 0x42, 0xe8, 0x9c, 0x71, 0x99, 0x94, 0x91, 0xe3, 0xaf, 0xac,
];

/// A display profile with these tags, all with the same content: no reader
/// checks more.
fn profile(space: &[u8; 4], tags: &[&[u8; 4]]) -> Vec<u8> {
    let mut profile = vec![0; 128];
    profile[8] = 4;
    profile[12..16].copy_from_slice(b"mntr");
    profile[16..20].copy_from_slice(space);
    profile[20..24].copy_from_slice(b"XYZ ");
    profile[36..40].copy_from_slice(b"acsp");
    let count = u32::try_from(tags.len()).unwrap();
    profile.extend(count.to_be_bytes());
    for tag in tags {
        profile.extend(*tag);
        profile.extend((132 + 12 * count).to_be_bytes());
        profile.extend(16_u32.to_be_bytes());
    }
    profile.extend(b"text\0\0\0\0A text.\0");
    let total = u32::try_from(profile.len()).unwrap();
    profile[..4].copy_from_slice(&total.to_be_bytes());
    profile
}

fn rgb_profile() -> Vec<u8> {
    let tags = [b"rXYZ", b"gXYZ", b"bXYZ", b"rTRC", b"gTRC", b"bTRC"];
    profile(b"RGB ", &tags)
}

fn gray_profile() -> Vec<u8> {
    profile(b"GRAY", &[b"wtpt", b"kTRC"])
}

fn colors() -> Image {
    image((40, 30), ChannelLayout::Rgb, |x, y| {
        vec![byte(noise(x, y)), byte(y * 8), byte(x + y)]
    })
}

fn grays() -> [Image; 4] {
    let size = (30, 20);
    let value = |x: u32, y: u32| byte(noise(x, y));
    [
        image(size, ChannelLayout::Gray, |x, y| vec![value(x, y)]),
        image(size, ChannelLayout::GrayAlpha, |x, y| {
            vec![value(x, y), byte(x)]
        }),
        image(size, ChannelLayout::Rgb, |x, y| vec![value(x, y); 3]),
        image16(size, ChannelLayout::Rgba, |x, y| {
            let gray = u16::try_from(noise(x, y) % 65536).unwrap();
            vec![gray, gray, gray, 500]
        }),
    ]
}

fn encode(image: &Image, metadata: &Metadata<'_>) -> Result<Vec<u8>, EncodeError> {
    let options = EncodeOptions::default();
    common::encode_with(&Jpeg2000Encoder::new(), image, metadata, &options)
}

/// The kind of metadata that an error names.
fn refused(result: Result<Vec<u8>, EncodeError>) -> MetadataKind {
    match result {
        Err(EncodeError::UnsupportedMetadata { kind, .. }) => kind,
        other => panic!("{other:?}"),
    }
}

#[test]
fn readers_get_the_same_metadata() {
    let icc = rgb_profile();
    let plain = encode(&colors(), &Metadata::default()).unwrap();
    for chosen in 0..8_u8 {
        let has = |bit: u8| chosen >> bit & 1 == 1;
        let mut metadata = Metadata::default();
        let mut uuids = Vec::new();
        if has(0) {
            metadata = metadata.with_icc_profile(&icc);
        }
        if has(1) {
            metadata = metadata.with_exif(EXIF);
            uuids.push((*b"JpgTiffExif->JP2", EXIF.to_vec()));
        }
        if has(2) {
            metadata = metadata.with_xmp(XMP.as_bytes());
            uuids.push((XMP_ID, XMP.as_bytes().to_vec()));
        }
        let file = encode(&colors(), &metadata).unwrap();
        let jp2 = container(&file);
        assert_eq!(jp2.uuids, uuids);
        // The metadata comes before the image.
        assert_eq!(jp2.boxes.last().unwrap(), "jp2c");
        let read = openjpeg::read_all(&file).unwrap().icc_profile;
        if has(0) {
            assert_eq!(jp2.color, Color::Profile(icc.clone()));
            assert_eq!(read.as_ref(), Some(&icc));
        } else {
            assert_eq!((jp2.color, read), (Color::Srgb, None));
        }
        assert_eq!(payload(&file), payload(&plain));
    }
}

#[test]
fn profiles_decide_the_channels() {
    let (gray, rgb) = (gray_profile(), rgb_profile());
    for image in grays() {
        for (profile, channels) in [(&gray, 1), (&rgb, 3)] {
            let metadata = Metadata::default().with_icc_profile(profile);
            let file = encode(&image, &metadata).unwrap();
            // The reader checks that the channels suit the profile.
            let jp2 = container(&file);
            assert_eq!(jp2.color, Color::Profile(profile.clone()));
            if channels == 1 {
                assert_eq!(jp2.palette, None);
            }
        }
    }
    // Few levels do not give a palette either.
    let few = image((60, 60), ChannelLayout::Gray, |x, y| {
        vec![byte(noise(x, y) % 3 * 50)]
    });
    let metadata = Metadata::default().with_icc_profile(&gray);
    let file = encode(&few, &metadata).unwrap();
    assert_eq!(container(&file).palette, None);
    // Only the last pixel has a color.
    let one = image((30, 20), ChannelLayout::Rgb, |x, y| {
        vec![7, 7, 7 + byte((x * y) / (29 * 19))]
    });
    let result = encode(&one, &metadata);
    let message = result.as_ref().unwrap_err().to_string();
    assert!(message.contains("gray"), "{message}");
    assert_eq!(refused(result), MetadataKind::IccProfile);
}

#[test]
fn a_requested_palette_has_colors() {
    let black = image((4, 4), ChannelLayout::Gray, |_, _| vec![0]);
    let encoder = Jpeg2000Encoder::new().with_palette(Palette::new([[0, 0, 0, 255]]).unwrap());
    let options = EncodeOptions::default();
    let with = |profile: &[u8]| {
        let metadata = Metadata::default().with_icc_profile(profile);
        common::encode_with(&encoder, &black, &metadata, &options)
    };
    assert!(with(&rgb_profile()).is_ok());
    assert_eq!(refused(with(&gray_profile())), MetadataKind::IccProfile);
}

#[test]
fn invalid_metadata_is_refused() {
    let good = rgb_profile();
    let mut wrong_length = good.clone();
    wrong_length.push(0);
    let mut wrong_signature = good.clone();
    wrong_signature[36] = b'x';
    let mut too_many_tags = good.clone();
    too_many_tags[128] = 0xff;
    let cmyk = profile(b"CMYK", &[]);
    for bad in [
        &[][..],
        &good[..131],
        &wrong_length,
        &wrong_signature,
        &too_many_tags,
        &cmyk,
    ] {
        let result = encode(&colors(), &Metadata::default().with_icc_profile(bad));
        assert_eq!(refused(result), MetadataKind::IccProfile);
    }
    for table in [b"A2B0", b"A2B1", b"A2B2"] {
        let tables = profile(b"RGB ", &[b"rXYZ", table]);
        let result = encode(&colors(), &Metadata::default().with_icc_profile(&tables));
        let message = result.as_ref().unwrap_err().to_string();
        assert!(message.contains("lookup tables"), "{message}");
        assert_eq!(refused(result), MetadataKind::IccProfile);
    }
    for bad in [&b""[..], b"Exif\0\0MM\0*", b"II\0*", b"MM*\0"] {
        let result = encode(&colors(), &Metadata::default().with_exif(bad));
        assert_eq!(refused(result), MetadataKind::Exif);
    }
    let result = encode(&colors(), &Metadata::default().with_xmp(b"a\xffb"));
    assert_eq!(refused(result), MetadataKind::Xmp);
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Metadata, pixel density and color space.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::Image;
use bit_perfect_core::{
    EncodeError, EncodeOptions, ImageEncoder, Metadata, MetadataKind, Palette, PayloadColor,
};
use bit_perfect_png::{ColorSpace, PixelDensity, PngColor, PngEncoder, RenderingIntent};
use common::{assert_decodes_to, chunk, names, payload, png_reader, rgba};

const EXIF: &[u8] = b"MM\0*\0\0\0\x08\0\0\0\0\0\0";
const XMP: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>caffè</x:xmpmeta>";

/// A display profile with only a copyright text: enough for libpng, which
/// refuses shorter ones.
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

fn byte(v: u32) -> u8 {
    u8::try_from(v % 256).unwrap()
}

fn gray() -> Image {
    rgba(40, 30, |x, y| {
        let v = byte(x * 5 + y);
        [v, v, v, 255]
    })
}

fn colors() -> Image {
    rgba(40, 30, |x, y| [byte(x * 6), byte(y * 8), byte(x + y), 255])
}

fn encode(
    encoder: &PngEncoder,
    image: &Image,
    metadata: &Metadata<'_>,
) -> Result<Vec<u8>, EncodeError> {
    let file = encoder.encode(image.view(), metadata, &EncodeOptions::default())?;
    assert_decodes_to(&file, image);
    Ok(file)
}

/// The kind of metadata that an error names.
fn refused(result: Result<Vec<u8>, EncodeError>) -> MetadataKind {
    match result {
        Err(EncodeError::UnsupportedMetadata { kind, .. }) => kind,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_reader_gets_the_same_metadata() {
    let icc = profile(b"RGB ");
    let metadata = Metadata::default()
        .with_icc_profile(&icc)
        .with_exif(EXIF)
        .with_xmp(XMP.as_bytes());
    let density = PixelDensity::per_meter(1000, 2000).unwrap();
    let encoder = PngEncoder::new()
        .with_density(density)
        .with_color_space(ColorSpace::Cicp {
            primaries: 9,
            transfer: 16,
            full_range: true,
        });
    let file = encode(&encoder, &colors(), &metadata).unwrap();
    assert_eq!(
        names(&file),
        [
            "IHDR", "cICP", "iCCP", "pHYs", "eXIf", "iTXt", "IDAT", "IEND"
        ]
    );
    let reader = png_reader(&file).unwrap();
    let info = reader.info();
    assert_eq!(info.icc_profile.as_deref(), Some(icc.as_slice()));
    assert_eq!(info.exif_metadata.as_deref(), Some(EXIF));
    let [text] = info.utf8_text.as_slice() else {
        panic!("one text was expected");
    };
    assert_eq!(text.keyword, "XML:com.adobe.xmp");
    assert!(!text.compressed);
    assert_eq!(text.get_text().unwrap(), XMP);
}

#[test]
fn metadata_comes_before_the_palette_only_if_it_must() {
    let icc = profile(b"RGB ");
    let metadata = Metadata::default().with_icc_profile(&icc).with_exif(EXIF);
    let image = rgba(40, 30, |x, y| {
        [byte(x * y % 5 * 50), 3, 4, byte(x % 2 * 255)]
    });
    let encoder = PngEncoder::new().with_density(PixelDensity::per_inch(72).unwrap());
    let file = encode(&encoder, &image, &metadata).unwrap();
    assert_eq!(
        names(&file),
        [
            "IHDR", "iCCP", "PLTE", "tRNS", "pHYs", "eXIf", "IDAT", "IEND"
        ]
    );
}

#[test]
fn profiles_limit_the_color_types() {
    let (rgb, gray_profile) = (profile(b"RGB "), profile(b"GRAY"));
    let rgb = Metadata::default().with_icc_profile(&rgb);
    let gray_profile = Metadata::default().with_icc_profile(&gray_profile);
    let color_type = |file: &[u8]| chunk(file, "IHDR")[9];
    let auto = PngEncoder::new();

    let file = encode(&auto, &gray(), &rgb).unwrap();
    assert!([2, 3, 6].contains(&color_type(&file)));
    let reader = png_reader(&file).unwrap();
    assert_eq!(reader.info().icc_profile.as_deref(), rgb.icc_profile);

    let file = encode(&auto, &gray(), &gray_profile).unwrap();
    assert_eq!(color_type(&file), 0);
    // Few levels, which would be smaller with a palette.
    let few = rgba(40, 30, |x, y| {
        let v = byte(x * x * y % 3 * 50 + 1);
        [v, v, v, 255]
    });
    assert_eq!(color_type(&encode(&auto, &few, &gray_profile).unwrap()), 0);
    assert_eq!(color_type(&encode(&auto, &few, &rgb).unwrap()), 3);

    let icc = MetadataKind::IccProfile;
    assert_eq!(refused(encode(&auto, &colors(), &gray_profile)), icc);

    let palette = PngColor::Indexed(Palette::new([[1, 1, 1, 255]]).unwrap());
    let one = rgba(2, 2, |_, _| [1, 1, 1, 255]);
    for (color, is_gray) in [
        (PngColor::Gray8, true),
        (PngColor::GrayAlpha16, true),
        (PngColor::Rgb8, false),
        (PngColor::Rgba16, false),
        (palette, false),
    ] {
        let encoder = PngEncoder::new().with_color(color);
        let (good, bad) = if is_gray {
            (&gray_profile, &rgb)
        } else {
            (&rgb, &gray_profile)
        };
        encode(&encoder, &one, good).unwrap();
        assert_eq!(refused(encode(&encoder, &one, bad)), icc, "{encoder:?}");
    }
}

#[test]
fn invalid_metadata_is_refused() {
    let encoder = PngEncoder::new();
    let encode = |metadata: &Metadata<'_>| encode(&encoder, &gray(), metadata);

    let good = profile(b"GRAY");
    let mut wrong_length = good.clone();
    wrong_length.push(0);
    let mut wrong_signature = good.clone();
    wrong_signature[36] = b'x';
    for bad in [&[][..], &good[..131], &wrong_length, &wrong_signature] {
        let result = encode(&Metadata::default().with_icc_profile(bad));
        assert_eq!(refused(result), MetadataKind::IccProfile);
    }
    let cmyk = profile(b"CMYK");
    let result = encode(&Metadata::default().with_icc_profile(&cmyk));
    assert_eq!(refused(result), MetadataKind::IccProfile);

    for bad in [&b""[..], b"Exif\0\0MM\0*", b"II\0*", b"MM*\0"] {
        let result = encode(&Metadata::default().with_exif(bad));
        assert_eq!(refused(result), MetadataKind::Exif);
    }
    encode(&Metadata::default().with_exif(b"II*\0")).unwrap();

    for bad in [&b"a\xffb"[..], b"a\0b"] {
        let result = encode(&Metadata::default().with_xmp(bad));
        assert_eq!(refused(result), MetadataKind::Xmp);
    }
}

#[test]
fn color_space() {
    let encoder = PngEncoder::new();
    for (intent, code) in [
        (RenderingIntent::Perceptual, 0),
        (RenderingIntent::RelativeColorimetric, 1),
        (RenderingIntent::Saturation, 2),
        (RenderingIntent::AbsoluteColorimetric, 3),
    ] {
        let encoder = encoder.clone().with_color_space(ColorSpace::Srgb(intent));
        let file = encode(&encoder, &colors(), &Metadata::default()).unwrap();
        assert_eq!(chunk(&file, "sRGB"), [code]);
        assert_eq!(names(&file), ["IHDR", "sRGB", "IDAT", "IEND"]);
    }
    for full_range in [true, false] {
        let encoder = encoder.clone().with_color_space(ColorSpace::Cicp {
            primaries: 9,
            transfer: 16,
            full_range,
        });
        let file = encode(&encoder, &colors(), &Metadata::default()).unwrap();
        assert_eq!(chunk(&file, "cICP"), [9, 16, 0, u8::from(full_range)]);
    }
    let icc = profile(b"RGB ");
    let metadata = Metadata::default().with_icc_profile(&icc);
    let encoder = encoder.with_color_space(ColorSpace::Srgb(RenderingIntent::default()));
    let result = encode(&encoder, &colors(), &metadata);
    assert_eq!(refused(result), MetadataKind::IccProfile);
}

#[test]
fn pixel_density() {
    let stored = |density| {
        let encoder = PngEncoder::new().with_density(density);
        let file = encode(&encoder, &colors(), &Metadata::default()).unwrap();
        let data = chunk(&file, "pHYs");
        let number = |i: usize| u32::from_be_bytes(data[i..i + 4].try_into().unwrap());
        (number(0), number(4), data[8])
    };
    let per_inch = |ppi| PixelDensity::per_inch(ppi).unwrap();
    assert_eq!(stored(per_inch(300)), (11811, 11811, 1));
    assert_eq!(stored(per_inch(72)), (2835, 2835, 1));
    assert_eq!(stored(per_inch(1)), (39, 39, 1));
    // 5000 meters per 127 inches exactly; half a pixel goes up.
    assert_eq!(stored(per_inch(127)), (5000, 5000, 1));
    let max = 2_147_483_647;
    assert_eq!(
        stored(PixelDensity::per_meter(1, max).unwrap()),
        (1, max, 1)
    );
    assert_eq!(stored(PixelDensity::ratio(2, 1).unwrap()), (2, 1, 0));

    for (x, y) in [(0, 1), (1, 0), (max + 1, 1), (1, u32::MAX)] {
        assert!(PixelDensity::per_meter(x, y).is_err());
        assert!(PixelDensity::ratio(x, y).is_err());
    }
    for ppi in [0, 54_546_085, u32::MAX] {
        assert!(PixelDensity::per_inch(ppi).is_err(), "{ppi}");
    }
    PixelDensity::per_inch(54_546_084).unwrap();
}

#[test]
fn the_payload_does_not_change() {
    let options = EncodeOptions::default();
    for image in [gray(), colors()] {
        let plain = PngEncoder::new();
        let expected = plain.encode_payload(image.view(), &options).unwrap();
        let metadata = Metadata::default().with_exif(EXIF).with_xmp(XMP.as_bytes());
        let file = encode(&plain, &image, &metadata).unwrap();
        assert_eq!(payload(&file).unwrap(), expected.data);

        let encoder = plain
            .with_density(PixelDensity::per_inch(300).unwrap())
            .with_color_space(ColorSpace::Srgb(RenderingIntent::Perceptual));
        let settings = encoder.encode_payload(image.view(), &options).unwrap();
        assert_eq!(settings, expected);
        let file = encode(&encoder, &image, &metadata).unwrap();
        assert_eq!(payload(&file).unwrap(), expected.data);
        assert!(!matches!(expected.layout.color, PayloadColor::Rgba));
    }
}

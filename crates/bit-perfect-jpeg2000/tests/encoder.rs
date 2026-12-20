// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The form in which images are stored.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::{self, Image, SampleBuf};
use bit_perfect_conformance::j2k::Color;
use bit_perfect_conformance::{jpeg2000, openjpeg};
use bit_perfect_core::{
    ChannelLayout, Effort, EncodeError, EncodeOptions, ImageEncoder, Metadata, Palette,
    PayloadColor, PayloadLayout,
};
use bit_perfect_jpeg2000::Jpeg2000Encoder;
use common::{byte, container, encode, image, image16, noise, stream};

fn layout_of(image: &Image) -> PayloadLayout {
    let options = EncodeOptions::default();
    let payload = Jpeg2000Encoder::new().encode_payload(image.view(), &options);
    // Also checks the pixels.
    encode(image).unwrap();
    payload.unwrap().layout
}

#[test]
fn a_minimal_file() {
    let image = image((90, 70), ChannelLayout::Rgb, |x, y| {
        vec![byte(noise(x, y)), byte(x), byte(y)]
    });
    let file = encode(&image).unwrap();
    let jp2 = container(&file);
    assert_eq!(jp2.boxes, ["jP  ", "ftyp", "jp2h", "jp2c"]);
    assert_eq!(jp2.header, ["ihdr", "colr"]);
    assert_eq!(jp2.color, Color::Srgb);
    assert_eq!(stream(&file).header.comments, 0);
}

#[test]
fn the_format() {
    let format = Jpeg2000Encoder::new().format();
    assert_eq!(format.name, "JPEG 2000");
    assert_eq!((format.extension, format.media_type), ("jp2", "image/jp2"));
    assert_eq!((format.max_width, format.max_height), (u32::MAX, u32::MAX));
}

#[test]
fn every_layout_keeps_its_form() {
    use ChannelLayout::{Gray, GrayAlpha, Rgb, Rgba};
    for (layout, color) in [
        (Gray, PayloadColor::Gray { transparent: None }),
        (GrayAlpha, PayloadColor::GrayAlpha),
        (Rgb, PayloadColor::Rgb { transparent: None }),
        (Rgba, PayloadColor::Rgba),
    ] {
        let channels = u32::from(layout.channels());
        let value = |c: u32, x: u32, y: u32| noise(x + 1000 * c, y);
        let eight = image((40, 30), layout, |x, y| {
            (0..channels).map(|c| byte(value(c, x, y))).collect()
        });
        let sixteen = image16((40, 30), layout, |x, y| {
            let sample = |c| u16::try_from(value(c, x, y) % 65536).unwrap();
            (0..channels).map(sample).collect()
        });
        for (image, bit_depth) in [(eight, 8), (sixteen, 16)] {
            let found = layout_of(&image);
            assert_eq!((found.width, found.height), (40, 30));
            assert_eq!(found.bit_depth, bit_depth, "{layout:?}");
            assert_eq!(found.color, color);
            let jp2 = container(&encode(&image).unwrap());
            assert_eq!(jp2.alpha, layout.has_alpha());
            let gray = channels < 3;
            assert_eq!(jp2.color, if gray { Color::Gray } else { Color::Srgb });
        }
    }
}

#[test]
fn exact_reductions() {
    let gray = PayloadColor::Gray { transparent: None };
    let value = |x, y| byte(noise(x, y));
    // 16 bits that fit in 8 give the same file.
    let eight = image((50, 20), ChannelLayout::Rgb, |x, y| {
        vec![value(x, y), 3, value(y, x)]
    });
    let sixteen = image16((50, 20), ChannelLayout::Rgb, |x, y| {
        [value(x, y), 3, value(y, x)]
            .map(|v| u16::from(v) * 257)
            .to_vec()
    });
    assert_eq!(encode(&eight).unwrap(), encode(&sixteen).unwrap());
    // One sample that does not.
    let mut almost = sixteen;
    let SampleBuf::U16(samples) = &mut almost.samples else {
        unreachable!()
    };
    samples[1234] = 0x1235;
    assert_eq!(layout_of(&almost).bit_depth, 16);

    // Opaque pixels with equal channels.
    let equal = image((50, 20), ChannelLayout::Rgba, |x, y| {
        let v = value(x, y);
        vec![v, v, v, 255]
    });
    let found = layout_of(&equal);
    assert_eq!((found.color, found.bit_depth), (gray.clone(), 8));

    // Few gray levels: never more bits than needed.
    for (levels, step, bits) in [(2, 255, 1), (4, 85, 2), (16, 17, 4)] {
        let few = image((50, 20), ChannelLayout::Gray, |x, y| {
            vec![byte(noise(x, y) / 7 % levels * step)]
        });
        let found = layout_of(&few);
        assert_eq!((found.color, found.bit_depth), (gray.clone(), bits));
    }
    // With alpha, samples stay at 8 bits.
    let alpha = image((9, 9), ChannelLayout::GrayAlpha, |x, y| {
        vec![byte(x % 2 * 255), byte(y % 2 * 255)]
    });
    assert!(layout_of(&alpha).bit_depth <= 8);
}

#[test]
fn few_colors_use_a_palette() {
    let colors = [
        [200, 10, 3],
        [9, 200, 77],
        [0, 0, 0],
        [255, 1, 255],
        [3, 4, 5],
    ];
    let few = image((120, 80), ChannelLayout::Rgb, |x, y| {
        colors[(noise(x / 2, y) % 5) as usize].to_vec()
    });
    let found = layout_of(&few);
    let PayloadColor::Indexed { palette } = found.color else {
        panic!("{found:?}");
    };
    assert_eq!((palette.len(), found.bit_depth), (5, 3));
    // Transparent colors too, whatever is under them.
    let transparent = image((120, 80), ChannelLayout::Rgba, |x, y| {
        let i = noise(x / 2, y) % 5;
        let [r, g, b] = colors[i as usize];
        vec![r, g, b, byte(i * 60)]
    });
    let file = encode(&transparent).unwrap();
    let jp2 = container(&file);
    assert!(jp2.alpha && jp2.palette.is_some());
    assert_eq!(jp2.header, ["ihdr", "colr", "pclr", "cmap", "cdef"]);
    // In a tiny image, the palette costs more than it saves.
    let tiny = image((2, 2), ChannelLayout::Rgb, |x, y| {
        colors[(x + 2 * y) as usize].to_vec()
    });
    assert_eq!(container(&encode(&tiny).unwrap()).palette, None);
}

#[test]
fn a_requested_palette_is_stored_whole() {
    let colors: Vec<[u8; 4]> = (0..20).map(|i| [i * 12, 255 - i, 7, 255]).collect();
    let two = image((70, 50), ChannelLayout::Rgb, |x, y| {
        colors[(noise(x, y) % 2 * 13) as usize][..3].to_vec()
    });
    let encoder = Jpeg2000Encoder::new().with_palette(Palette::new(colors.clone()).unwrap());
    let options = EncodeOptions::default();
    let encode =
        |image: &Image| common::encode_with(&encoder, image, &Metadata::default(), &options);
    let file = encode(&two).unwrap();
    assert_eq!(container(&file).palette, Some(colors));
    assert_eq!(stream(&file).header.bit_depth, 5);
    let other = image((3, 1), ChannelLayout::Rgb, |x, _| vec![byte(x), 0, 0]);
    let result = encode(&other);
    assert!(
        matches!(
            result,
            Err(EncodeError::ColorNotInPalette { x: 0, y: 0, .. })
        ),
        "{result:?}"
    );
}

#[test]
fn the_payload_is_a_file() {
    let image = image((150, 140), ChannelLayout::Rgba, |x, y| {
        vec![byte(x), byte(noise(x, y) % 9), byte(x + y), byte(y)]
    });
    let payload = Jpeg2000Encoder::new()
        .encode_payload(image.view(), &EncodeOptions::default())
        .unwrap();
    for decode in [openjpeg::decode_codestream, jpeg2000::decode_codestream] {
        let decoded = decode(&payload.data).unwrap().into_image().unwrap();
        assert_eq!(decoded, image);
    }
}

/// Sharp shapes do not need the wavelet.
#[test]
fn images_without_smooth_areas_have_no_levels() {
    let images = images::benchmark();
    let (_, image) = images.iter().find(|(n, _)| n.starts_with("mask")).unwrap();
    let decoded = stream(&encode(image).unwrap());
    assert!(decoded.tiles.iter().all(|t| t.styles[0].levels == 0));
}

/// The choices of an effort are among those of the next ones.
#[test]
fn files_do_not_grow_with_the_effort() {
    for (name, image) in images::benchmark() {
        let mut last = usize::MAX;
        for effort in 0..=9 {
            let options = EncodeOptions::default().with_effort(Effort::new(effort).unwrap());
            let file = Jpeg2000Encoder::new()
                .encode(image.view(), &Metadata::default(), &options)
                .unwrap();
            assert!(file.len() <= last, "{name} at {effort}");
            last = file.len();
        }
    }
}

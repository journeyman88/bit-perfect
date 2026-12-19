// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Files, layouts, limits and the choice of the smallest candidate.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::vp8l::Transform;
use bit_perfect_core::{
    ChannelLayout, Effort, EncodeError, EncodeOptions, ImageEncoder, Metadata, Palette,
    PayloadColor, Preset,
};
use bit_perfect_webp::WebpEncoder;
use common::{byte, chunk, encode, encode_with, image, names, rgba, stream, wrap};

fn efforts() -> impl Iterator<Item = EncodeOptions> {
    (0..=9).map(|effort| EncodeOptions::default().with_effort(Effort::new(effort).unwrap()))
}

#[test]
fn minimal_file() {
    let file = encode(&rgba(1, 1, |_, _| [1, 2, 3, 4])).unwrap();
    assert_eq!(names(&file), ["VP8L"]);
    assert_eq!(file.len() % 2, 0);
    let payload = chunk(&file, "VP8L").unwrap();
    assert_eq!(wrap(&payload), file);
}

#[test]
fn layouts() {
    let size = (20, 10);
    let options = EncodeOptions::default();
    let opaque = PayloadColor::Rgb { transparent: None };
    for (image, color) in [
        (
            image(size, ChannelLayout::Gray, |x, y| vec![byte(x * y)]),
            &opaque,
        ),
        (
            image(size, ChannelLayout::GrayAlpha, |x, _| vec![byte(x), 255]),
            &opaque,
        ),
        (
            image(size, ChannelLayout::GrayAlpha, |x, y| {
                vec![byte(x), byte(255 - x * y / 171)]
            }),
            &PayloadColor::Rgba,
        ),
        (
            image(size, ChannelLayout::Rgb, |x, y| {
                vec![byte(x * 9), byte(y), 7]
            }),
            &opaque,
        ),
        (rgba(20, 10, |x, y| [byte(x * y), 1, 2, 255]), &opaque),
        (
            rgba(20, 10, |x, y| [byte(x * y), 1, 2, byte(x)]),
            &PayloadColor::Rgba,
        ),
    ] {
        let payload = WebpEncoder::new()
            .encode_payload(image.view(), &options)
            .unwrap();
        assert_eq!(payload.layout.bit_depth, 8);
        assert_eq!(&payload.layout.color, color);
        let file = encode(&image).unwrap();
        assert_eq!(stream(&file).alpha, color == &PayloadColor::Rgba);
    }
}

#[test]
fn the_palette_may_have_transparent_colors_that_are_not_used() {
    let image = rgba(9, 9, |x, _| [byte(x % 2), 0, 0, 255]);
    let colors = [[9, 9, 9, 0], [1, 0, 0, 255], [0, 0, 0, 255]];
    let encoder = WebpEncoder::new().with_palette(Palette::new(colors).unwrap());
    let options = EncodeOptions::default();
    let payload = encoder.encode_payload(image.view(), &options).unwrap();
    assert_eq!(
        payload.layout.color,
        PayloadColor::Rgb { transparent: None }
    );
    let file = encode_with(&encoder, &image, &Metadata::default(), &options).unwrap();
    assert!(!stream(&file).alpha);
    assert_eq!(stream(&file).palette(), Some(&colors[..]));
}

#[test]
fn a_requested_palette_is_stored_whole() {
    let image = rgba(40, 30, |x, y| [byte(x * y % 2 * 5), 0, 0, 255]);
    let colors: Vec<[u8; 4]> = (0..20).map(|i| [19 - i, 0, 0, 255]).collect();
    let encoder = WebpEncoder::new().with_palette(Palette::new(colors.clone()).unwrap());
    for options in efforts() {
        let file = encode_with(&encoder, &image, &Metadata::default(), &options).unwrap();
        assert_eq!(stream(&file).palette(), Some(&colors[..]));
    }
    let other = rgba(2, 2, |_, _| [77, 0, 0, 255]);
    let result = encode_with(
        &encoder,
        &other,
        &Metadata::default(),
        &EncodeOptions::default(),
    );
    assert!(matches!(result, Err(EncodeError::ColorNotInPalette { .. })));
}

#[test]
fn samples_of_16_bits() {
    let eight = rgba(31, 12, |x, y| [byte(x * 8), byte(y), byte(x * y), 255]);
    let SampleBuf::U8(samples) = &eight.samples else {
        panic!("8 bits");
    };
    let mut wide: Vec<u16> = samples.iter().map(|&v| u16::from(v) * 257).collect();
    let sixteen = |samples: &[u16]| Image {
        samples: SampleBuf::U16(samples.to_vec()),
        ..eight.clone()
    };
    assert_eq!(encode(&sixteen(&wide)).unwrap(), encode(&eight).unwrap());
    *wide.last_mut().unwrap() = 65534;
    assert!(matches!(
        encode(&sixteen(&wide)),
        Err(EncodeError::UnsupportedBitDepth {
            bit_depth: 16,
            max_bit_depth: 8
        })
    ));
}

#[test]
fn size_limits() {
    let format = WebpEncoder::new().format();
    assert_eq!((format.name, format.extension), ("WebP", "webp"));
    assert_eq!(format.media_type, "image/webp");
    for (width, height) in [(16384, 1), (1, 16384), (16384, 3)] {
        encode(&rgba(width, height, |x, y| [byte(x * 3), byte(y), 1, 255])).unwrap();
    }
    for (width, height) in [(16385, 1), (1, 16385)] {
        let result = encode(&rgba(width, height, |_, _| [0; 4]));
        let Err(error) = result else {
            panic!("{width}x{height} was accepted");
        };
        let message = error.to_string();
        assert!(
            message.contains("16385") && message.contains("16384"),
            "{message}"
        );
    }
}

/// The transforms that a file uses, without their parameters.
fn tools(file: &[u8]) -> Vec<&'static str> {
    let transforms = stream(file).transforms;
    let name = |t: &Transform| match t {
        Transform::Predictor { .. } => "predictor",
        Transform::Color { .. } => "color",
        Transform::SubtractGreen => "green",
        Transform::Palette(_) => "palette",
    };
    transforms.iter().map(name).collect()
}

#[test]
fn the_smallest_candidate_is_written() {
    // A smooth image of 100 colors, whose palette would cost more.
    let smooth = rgba(100, 60, |x, _| [byte(x), byte(x), byte(x), 255]);
    let file = encode(&smooth).unwrap();
    assert!(!tools(&file).contains(&"palette"), "{:?}", tools(&file));
    // Two colors without any order.
    let noisy = rgba(96, 60, |x, y| {
        let mixed = (x + y * 100 + 1).wrapping_mul(0x9e37_79b1);
        let bit = (mixed ^ mixed >> 13).wrapping_mul(0x85eb_ca77) >> 31;
        [byte(bit * 200), byte(bit * 90), 3, 255]
    });
    let file = encode(&noisy).unwrap();
    assert!(tools(&file).contains(&"palette"));
    assert!(file.len() < 96 * 60 / 8 + 100);
}

#[test]
fn on_a_tie_the_first_candidate_is_written() {
    // One color: every order of the palette gives the same file, and nothing
    // can be saved by a prediction.
    let flat = rgba(50, 50, |_, _| [1, 2, 3, 255]);
    for options in efforts() {
        let file = encode_with(&WebpEncoder::new(), &flat, &Metadata::default(), &options).unwrap();
        let tools = tools(&file);
        assert!(!tools.contains(&"predictor"), "{tools:?}");
        assert!(file.len() < 50);
    }
}

#[test]
fn efforts_and_presets_on_an_image_with_every_kind_of_area() {
    let image = rgba(170, 130, |x, y| match (x / 40 + y / 40) % 4 {
        0 => [byte(x * 2), byte(x + y), byte(y * 2), 255],
        1 => [200, 10, byte(x / 3 % 2 * 90), 255],
        2 => {
            let noise = (x * 7919 + y * 104_729) ^ (x * y * 31);
            [byte(noise), byte(noise / 7), byte(noise / 49), 255]
        }
        _ => [byte(x), byte(x), byte(x), byte(y * 3)],
    });
    for options in efforts() {
        for preset in [
            Preset::Generic,
            Preset::Photo,
            Preset::Picture,
            Preset::Graphics,
        ] {
            let options = options.clone().with_preset(preset);
            encode_with(&WebpEncoder::new(), &image, &Metadata::default(), &options).unwrap();
        }
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Imposed color types.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::{self, Image, SampleBuf};
use bit_perfect_core::{
    ChannelLayout, EncodeError, EncodeOptions, EncodedPayload, ImageEncoder, Metadata, Palette,
    PayloadColor,
};
use bit_perfect_png::{PngColor, PngEncoder};
use common::{encode, header, layout, next_frame, png_reader, push_chunk, rgba, set_pixel};

const TYPES: [(PngColor, PayloadColor, u8); 8] = {
    const GRAY: PayloadColor = PayloadColor::Gray { transparent: None };
    const RGB: PayloadColor = PayloadColor::Rgb { transparent: None };
    [
        (PngColor::Gray8, GRAY, 8),
        (PngColor::GrayAlpha8, PayloadColor::GrayAlpha, 8),
        (PngColor::Rgb8, RGB, 8),
        (PngColor::Rgba8, PayloadColor::Rgba, 8),
        (PngColor::Gray16, GRAY, 16),
        (PngColor::GrayAlpha16, PayloadColor::GrayAlpha, 16),
        (PngColor::Rgb16, RGB, 16),
        (PngColor::Rgba16, PayloadColor::Rgba, 16),
    ]
};

fn has_alpha(color: &PayloadColor) -> bool {
    matches!(color, PayloadColor::GrayAlpha | PayloadColor::Rgba)
}

fn is_gray(color: &PayloadColor) -> bool {
    matches!(color, PayloadColor::Gray { .. } | PayloadColor::GrayAlpha)
}

/// Whether the type stores the image, according to its pixels.
fn fits(image: &Image, color: &PayloadColor, depth: u8) -> bool {
    let pixels = image.rgba16();
    (depth == 16 || image.fits_8_bits())
        && (has_alpha(color) || pixels.iter().all(|p| p[3] == u16::MAX))
        && (!is_gray(color) || pixels.iter().all(|p| p[0] == p[1] && p[1] == p[2]))
}

#[test]
fn the_layout_does_not_depend_on_the_pixels() {
    let mut accepted = [0; TYPES.len()];
    for test in images::all() {
        for (i, (color, stored, depth)) in TYPES.into_iter().enumerate() {
            let encoder = PngEncoder::new().with_color(color.clone());
            let result = encode(&encoder, &test.image);
            if fits(&test.image, &stored, depth) {
                result.unwrap_or_else(|e| panic!("{} as {color:?}: {e}", test.name));
                let layout = layout(&encoder, &test.image);
                assert_eq!((layout.color, layout.bit_depth), (stored, depth));
                accepted[i] += 1;
            } else {
                assert!(
                    matches!(result, Err(EncodeError::ColorTypeMismatch { .. })),
                    "{} as {color:?}: {result:?}",
                    test.name
                );
            }
        }
    }
    assert!(accepted.iter().all(|&n| n > 10), "{accepted:?}");
}

#[test]
fn errors_give_the_first_pixel_that_does_not_fit() {
    let gray = Image {
        samples: SampleBuf::U16(vec![0x4242; 9 * 6 * 4]),
        ..rgba(9, 6, |_, _| [0; 4])
    };
    let mut gray = gray;
    for y in 0..6 {
        for x in 0..9 {
            set_pixel(&mut gray, (x, y), &[0x4242, 0x4242, 0x4242, 0xffff]);
        }
    }
    for (color, pixel, reason) in [
        (
            PngColor::Rgb8,
            [0x4242, 0x4242, 0x4242, 0xfefe],
            "it is not opaque",
        ),
        (
            PngColor::Gray16,
            [0x4242, 0x4242, 0x4242, 0],
            "it is not opaque",
        ),
        (
            PngColor::Gray8,
            [0x4242, 0x4242, 0x4343, 0xffff],
            "it is not gray",
        ),
        (
            PngColor::GrayAlpha16,
            [0x4242, 0x4243, 0x4242, 0xffff],
            "it is not gray",
        ),
        (
            PngColor::Rgba8,
            [0x4242, 0x4242, 0x4243, 0xffff],
            "its samples need 16 bits",
        ),
        (
            PngColor::GrayAlpha8,
            [0x4242, 0x4242, 0x4242, 0x8000],
            "its samples need 16 bits",
        ),
    ] {
        let mut image = gray.clone();
        let encoder = PngEncoder::new().with_color(color.clone());
        encode(&encoder, &image).unwrap();
        // The one to report, then one after it and one further left.
        for position in [(5, 2), (6, 2), (1, 4)] {
            set_pixel(&mut image, position, &pixel);
        }
        let expected = EncodeError::ColorTypeMismatch { x: 5, y: 2, reason };
        assert_eq!(encode(&encoder, &image), Err(expected.clone()), "{color:?}");
        let payload = encoder.encode_payload(image.view(), &EncodeOptions::default());
        assert_eq!(payload, Err(expected), "{color:?}");
    }
}

#[test]
fn the_depth_of_a_palette_depends_on_its_length() {
    let image = rgba(5, 5, |_, _| [1, 2, 3, 255]);
    for (count, depth) in [
        (1, 1),
        (2, 1),
        (3, 2),
        (4, 2),
        (5, 4),
        (16, 4),
        (17, 8),
        (256, 8),
    ] {
        let colors = vec![[1, 2, 3, 255]; count];
        let palette = Palette::new(colors.clone()).unwrap();
        let encoder = PngEncoder::new().with_palette(palette.clone());
        assert_eq!(
            encoder,
            PngEncoder::new().with_color(PngColor::Indexed(palette))
        );
        encode(&encoder, &image).unwrap();
        let layout = layout(&encoder, &image);
        assert_eq!(layout.bit_depth, depth, "{count} colors");
        assert_eq!(layout.color, PayloadColor::Indexed { palette: colors });
    }
}

/// An APNG with a frame for each payload, in which the first is also the image
/// for the readers without animations.
fn animation(payloads: &[EncodedPayload]) -> Vec<u8> {
    let layout = &payloads[0].layout;
    let mut file = header(layout);
    let count = u32::try_from(payloads.len()).unwrap();
    let control = [count.to_be_bytes(), 0_u32.to_be_bytes()].concat();
    push_chunk(&mut file, b"acTL", &control);
    let mut sequence = 0_u32;
    for (i, payload) in payloads.iter().enumerate() {
        assert_eq!(payload.layout, *layout, "the frames share the header");
        let mut control = Vec::new();
        for value in [sequence, layout.width, layout.height, 0, 0] {
            control.extend(value.to_be_bytes());
        }
        // A tenth of a second; nothing to dispose of or to blend.
        control.extend([0, 1, 0, 10, 0, 0]);
        push_chunk(&mut file, b"fcTL", &control);
        sequence += 1;
        if i == 0 {
            push_chunk(&mut file, b"IDAT", &payload.data);
        } else {
            let data = [&sequence.to_be_bytes(), payload.data.as_slice()].concat();
            push_chunk(&mut file, b"fdAT", &data);
            sequence += 1;
        }
    }
    push_chunk(&mut file, b"IEND", &[]);
    file
}

#[test]
fn payloads_are_frames_of_an_animation() {
    let byte = |v: u32| u8::try_from(v % 256).unwrap();
    let colors = vec![
        [0, 0, 0, 0],
        [255, 0, 0, 255],
        [0, 99, 0, 255],
        [0, 0, 9, 128],
    ];
    let indexed = [
        rgba(31, 17, |_, _| [255, 0, 0, 255]),
        rgba(31, 17, |x, y| colors[((x * y) % 4) as usize]),
    ];
    let direct = [
        rgba(31, 17, |_, _| [255, 0, 0, 255]),
        rgba(31, 17, |x, y| {
            [byte(x * 9), byte(y * 17), byte(x * y), byte(x + y * 5)]
        }),
    ];
    let palette = Palette::new(colors.clone()).unwrap();
    for (encoder, images) in [
        (PngEncoder::new().with_palette(palette), indexed),
        (PngEncoder::new().with_color(PngColor::Rgba8), direct),
    ] {
        let payloads = images.each_ref().map(|image| {
            let payload = encoder.encode_payload(image.view(), &EncodeOptions::default());
            payload.unwrap()
        });
        let file = animation(&payloads);
        let mut reader = png_reader(&file).unwrap();
        assert_eq!(reader.info().animation_control().unwrap().num_frames, 2);
        for image in &images {
            let frame = next_frame(&mut reader).unwrap();
            assert!(frame.rgba16() == image.rgba16(), "{encoder:?}");
        }
    }
}

#[test]
fn a_setting_does_not_prevent_dynamic_use() {
    let encoders: Vec<Box<dyn ImageEncoder>> = vec![
        Box::new(PngEncoder::new()),
        Box::new(PngEncoder::new().with_color(PngColor::Gray8)),
    ];
    let samples = SampleBuf::U8(vec![7]);
    let image = Image {
        width: 1,
        height: 1,
        layout: ChannelLayout::Gray,
        samples,
    };
    for encoder in encoders {
        let options = EncodeOptions::default();
        let file = encoder.encode(image.view(), &Metadata::default(), &options);
        common::assert_decodes_to(&file.unwrap(), &image);
    }
}

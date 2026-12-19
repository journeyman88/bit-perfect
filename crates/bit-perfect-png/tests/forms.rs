// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The form chosen for an image: every reduction happens when it is exact, and
//! never when a single pixel prevents it.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::inflate::{self, Format};
use bit_perfect_conformance::libpng;
use bit_perfect_core::deflate::{DeflateOptions, zlib};
use bit_perfect_core::{
    ChannelLayout, Effort, EncodeError, EncodeOptions, EncodedPayload, ImageEncoder, ImageView,
    Metadata, PayloadColor, PayloadLayout, Preset, Samples,
};
use bit_perfect_png::PngEncoder;
use common::{chunks, encode, layout, names, rgba, set_pixel};

const GRAY: PayloadColor = PayloadColor::Gray { transparent: None };
const RGB: PayloadColor = PayloadColor::Rgb { transparent: None };

/// Checks that the file is exact and returns the form and the depth.
fn form(image: &Image) -> (PayloadColor, u8) {
    let encoder = PngEncoder::new();
    encode(&encoder, image).unwrap();
    let layout = layout(&encoder, image);
    (layout.color, layout.bit_depth)
}

fn byte(v: u32) -> u8 {
    u8::try_from(v % 256).unwrap()
}

/// More than 256 colors, which change smoothly.
fn many_colors(x: u32, y: u32) -> [u8; 4] {
    [byte(x * 4), byte(y * 4), byte(x + y), 255]
}

/// Without any regularity, so that the size depends only on the bits.
fn noise(x: u32, y: u32) -> u32 {
    let v = (x << 16 | y).wrapping_add(1).wrapping_mul(0x9e37_79b1);
    (v ^ (v >> 15)).wrapping_mul(0x85eb_ca77)
}

fn wide(image: &Image) -> Image {
    let SampleBuf::U8(samples) = &image.samples else {
        panic!("already wide");
    };
    Image {
        samples: SampleBuf::U16(samples.iter().map(|&v| u16::from(v) * 257).collect()),
        ..image.clone()
    }
}

#[test]
fn sixteen_bits_are_kept_only_if_needed() {
    let mut image = wide(&rgba(64, 64, many_colors));
    assert_eq!(form(&image), (RGB, 8));
    set_pixel(&mut image, (63, 63), &[0x1212, 0x3434, 0x5657, 0xffff]);
    assert_eq!(form(&image), (RGB, 16));
    // Alpha too.
    let mut image = wide(&rgba(64, 64, many_colors));
    set_pixel(&mut image, (63, 63), &[0, 0, 0, 0xfffe]);
    assert_eq!(form(&image), (PayloadColor::Rgba, 16));
}

#[test]
fn gray_is_recognized() {
    let mut image = rgba(64, 64, |x, y| {
        let v = byte(x + y * 2);
        [v, v, v, 255]
    });
    assert_eq!(form(&image), (GRAY, 8));
    set_pixel(&mut image, (10, 20), &[50, 50, 51, 255]);
    let (color, _) = form(&image);
    assert!(
        matches!(
            color,
            PayloadColor::Rgb { .. } | PayloadColor::Indexed { .. }
        ),
        "{color:?}"
    );
}

#[test]
fn gray_levels_use_the_fewest_bits() {
    // The step between the levels, and the bits they need.
    for (step, bits, between) in [(255, 1, 85), (85, 2, 17), (17, 4, 1)] {
        let levels = 255 / step + 1;
        let mut image = rgba(64, 64, |x, y| {
            // Irregular, so that the size depends on the bits.
            let v = byte((x * x * 7 + y * y * 3 + x * y) / 5 % levels * step);
            [v, v, v, 255]
        });
        assert_eq!(form(&image), (GRAY, bits));
        set_pixel(&mut image, (5, 5), &[between, between, between, 255]);
        let (color, depth) = form(&image);
        assert!(color != GRAY || depth > bits, "{bits} bits: {color:?}");
    }
}

#[test]
fn alpha_is_dropped_if_every_pixel_is_opaque() {
    let mut image = rgba(64, 64, many_colors);
    assert_eq!(form(&image), (RGB, 8));
    set_pixel(&mut image, (1, 2), &[1, 2, 3, 254]);
    assert_eq!(form(&image), (PayloadColor::Rgba, 8));
}

#[test]
fn one_transparent_color() {
    let key = |x: u32, y: u32| {
        if (x / 8 + y / 8).is_multiple_of(2) {
            [255, 0, 255, 0]
        } else {
            many_colors(x, y)
        }
    };
    let image = rgba(64, 64, key);
    let transparent = Some([255, 0, 255]);
    assert_eq!(form(&image), (PayloadColor::Rgb { transparent }, 8));
    for (position, color) in [
        // Another transparent color.
        ((0, 0), [254, 0, 255, 0]),
        // Partial transparency.
        ((0, 0), [255, 0, 255, 1]),
        // The same color, but opaque, before and after the others.
        ((8, 0), [255, 0, 255, 255]),
        ((63, 55), [255, 0, 255, 255]),
    ] {
        let mut image = image.clone();
        set_pixel(&mut image, position, &color);
        assert_eq!(form(&image), (PayloadColor::Rgba, 8), "{color:?}");
    }
}

#[test]
fn one_transparent_gray_level() {
    let image = |bits: u32| {
        rgba(64, 64, move |x, y| {
            let v = byte((x * x * 7 + y * y * 3) / 5 % (1 << bits) * (255 / ((1 << bits) - 1)));
            [v, v, v, if v == 0 { 0 } else { 255 }]
        })
    };
    let transparent = Some(0);
    assert_eq!(form(&image(8)), (PayloadColor::Gray { transparent }, 8));
    for bits in [1, 2, 4] {
        // The last level is transparent, to see it in the units of the depth.
        let last = (1 << bits) - 1;
        let image = rgba(128, 128, |x, y| {
            let level = noise(x, y) >> (32 - bits);
            let v = byte(level * (255 / last));
            [v, v, v, if level == last { 0 } else { 255 }]
        });
        let transparent = Some(byte(last).into());
        let expected = (PayloadColor::Gray { transparent }, byte(bits));
        assert_eq!(form(&image), expected);
    }

    let mut image = image(8);
    set_pixel(&mut image, (3, 3), &[7, 7, 7, 0]);
    let (color, _) = form(&image);
    assert!(!matches!(color, PayloadColor::Gray { .. }), "{color:?}");
}

/// Every transparent level, in files written without the encoder. Not all
/// decoders support them, but libpng, the reference, and the `png` crate do.
#[test]
fn a_transparent_level_in_few_bits_is_valid() {
    for bits in [1_u8, 2, 4] {
        let count = 1 << bits;
        for key in 0..count {
            // One row of 8 pixels, whose levels go around.
            let level = |x: u32| byte(x) % count;
            let row = (0..8).fold(0_u32, |row, x| row << bits | u32::from(level(x)));
            let mut rows = vec![0];
            rows.extend(&row.to_be_bytes()[4 - usize::from(bits)..]);
            let payload = EncodedPayload {
                data: zlib(&rows, &DeflateOptions::default()),
                layout: PayloadLayout {
                    width: 8,
                    height: 1,
                    bit_depth: bits,
                    color: PayloadColor::Gray {
                        transparent: Some(key.into()),
                    },
                },
            };
            let expected = rgba(8, 1, |x, _| {
                let v = level(x) * (255 / (count - 1));
                [v, v, v, if level(x) == key { 0 } else { 255 }]
            });
            let file = common::wrap(&payload);
            let name = format!("{bits} bits, level {key}");
            for decoded in [libpng::decode(&file), common::decode_with_png(&file)] {
                assert!(decoded.unwrap().rgba16() == expected.rgba16(), "{name}");
            }
        }
    }
}

#[test]
fn sixteen_bit_transparent_color() {
    let image = Image {
        width: 64,
        height: 64,
        layout: ChannelLayout::GrayAlpha,
        samples: SampleBuf::U16(
            (0..64 * 64)
                .flat_map(|i: u16| {
                    if i.is_multiple_of(5) {
                        [999, 0]
                    } else {
                        [i * 16 + 1, u16::MAX]
                    }
                })
                .collect(),
        ),
    };
    let transparent = Some(999);
    assert_eq!(form(&image), (PayloadColor::Gray { transparent }, 16));
}

#[test]
fn palettes_use_the_fewest_bits() {
    for (count, bits) in [
        (1, 1),
        (2, 1),
        (3, 2),
        (4, 2),
        (5, 4),
        (16, 4),
        (17, 8),
        (256, 8),
    ] {
        let image = rgba(128, 128, |x, y| {
            // Every color in the first rows, then no order.
            let i = (x * x * 7 + y * y * 3 + x * y) / 5 % count;
            let i = if y == 0 { x % count } else { i };
            let i = if y == 1 { (x + 128) % count } else { i };
            [
                byte(i * 37 + 1),
                byte(i * i),
                byte(i),
                if i % 3 == 1 { 128 } else { 255 },
            ]
        });
        let (color, depth) = form(&image);
        let PayloadColor::Indexed { palette } = color else {
            panic!("{count} colors: {color:?}");
        };
        assert_eq!(palette.len(), usize::try_from(count).unwrap());
        assert_eq!(depth, bits, "{count} colors");
        // The opaque colors are last, so that tRNS is short.
        assert!(palette.is_sorted_by_key(|c| c[3] == 255));
    }
}

#[test]
fn too_many_colors_for_a_palette() {
    // 257 colors, the last one in the last pixel.
    let color = |i: u32| [byte(i * 37), byte(i * i), byte(i), 255];
    let mut image = rgba(64, 64, |x, y| {
        // Every color, and then no order that filters could use.
        color(if y < 4 {
            x + y * 64
        } else {
            x * x * 7 + y * y * 3 + x * y / 5
        })
    });
    assert!(matches!(form(&image), (PayloadColor::Indexed { .. }, 8)));
    // One more.
    set_pixel(&mut image, (63, 63), &[1, 0, 0, 255]);
    assert_eq!(form(&image), (RGB, 8));
}

#[test]
fn small_images_avoid_palettes_that_do_not_pay_off() {
    let image = rgba(8, 8, |x, y| [byte(x * 30), byte(y * 30), 7, 255]);
    for level in 0..=9 {
        let options = EncodeOptions::default().with_effort(Effort::new(level).unwrap());
        let payload = PngEncoder::new().encode_payload(image.view(), &options);
        assert_eq!(payload.unwrap().layout.color, RGB, "effort {level}");
    }
}

#[test]
fn minimal_files() {
    let image = rgba(64, 64, many_colors);
    let file = encode(&PngEncoder::new(), &image).unwrap();
    assert_eq!(names(&file), ["IHDR", "IDAT", "IEND"]);
    let header = &chunks(&file).unwrap()[0].data;
    assert_eq!(header[8..], [8, 2, 0, 0, 0], "not interlaced");

    // An opaque palette has no tRNS.
    let image = rgba(64, 64, |x, y| [byte((x * x + y * 5) % 7 * 30), 1, 2, 255]);
    let file = encode(&PngEncoder::new(), &image).unwrap();
    assert_eq!(names(&file), ["IHDR", "PLTE", "IDAT", "IEND"]);
}

/// Every candidate of a small image is compressed completely, and the form
/// imposed here is one of them.
#[test]
fn the_smallest_candidate_is_written() {
    use bit_perfect_png::PngColor;
    let soft = rgba(40, 40, |x, y| {
        [byte(x * 6), byte(x * 6), byte(y / 4 * 25), 255]
    });
    let flat = rgba(40, 40, |x, y| [byte((x * x + y) % 11 * 20), 9, 80, 255]);
    let tiny = rgba(3, 3, |x, y| [byte(x * 90), byte(y * 90), 0, 255]);
    for (name, image) in [("soft", soft), ("flat", flat), ("tiny", tiny)] {
        for level in 5..=9 {
            let options = EncodeOptions::default().with_effort(Effort::new(level).unwrap());
            let size = |encoder: PngEncoder| {
                let file = encoder.encode(image.view(), &Metadata::default(), &options);
                file.unwrap().len()
            };
            let chosen = size(PngEncoder::new());
            let direct = size(PngEncoder::new().with_color(PngColor::Rgb8));
            assert!(
                chosen <= direct,
                "{name}, effort {level}: {chosen}, {direct}"
            );
        }
    }
}

/// Every filter gives the same size here, so the first strategy must win.
#[test]
fn ties_go_to_the_first_candidate() {
    let image = rgba(1, 1, |_, _| [9, 80, 200, 255]);
    for preset in [Preset::Generic, Preset::Graphics] {
        let options = EncodeOptions::default()
            .with_effort(Effort::MAX)
            .with_preset(preset);
        let payload = PngEncoder::new().encode_payload(image.view(), &options);
        let payload = payload.unwrap();
        // No filter, then the pixel.
        let rows = [0, 9, 80, 200];
        assert_eq!(inflate::check(&payload.data, Format::Zlib, &rows), Ok(()));
    }
}

#[test]
fn format_and_size_limit() {
    let format = PngEncoder::new().format();
    assert_eq!(
        (format.name, format.extension, format.media_type),
        ("PNG", "png", "image/png")
    );
    let max = 2_147_483_647;
    assert_eq!((format.max_width, format.max_height), (max, max));
}

/// The samples are never read, so their memory is never really used.
#[cfg(target_pointer_width = "64")]
#[test]
fn larger_images_are_refused() {
    let samples = vec![0; 1 << 31];
    for (width, height) in [(1 << 31, 1), (1, 1 << 31)] {
        let image = ImageView::new(width, height, ChannelLayout::Gray, Samples::U8(&samples));
        let image = image.unwrap();
        let expected = EncodeError::ImageTooLarge {
            width,
            height,
            max_width: i32::MAX.unsigned_abs(),
            max_height: i32::MAX.unsigned_abs(),
        };
        let options = EncodeOptions::default();
        let encoder = PngEncoder::new();
        assert_eq!(
            encoder.encode(image, &Metadata::default(), &options),
            Err(expected.clone())
        );
        assert_eq!(encoder.encode_payload(image, &options), Err(expected));
    }
}

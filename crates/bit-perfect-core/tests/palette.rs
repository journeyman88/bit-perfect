// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Palettes and the mapping of images to indices.

#![allow(clippy::default_numeric_fallback)]

use bit_perfect_core::{ChannelLayout, EncodeError, ImageView, InputError, Palette, Samples};

const RED: [u8; 4] = [255, 0, 0, 255];
const GRAY: [u8; 4] = [9, 9, 9, 255];
const CLEAR_RED: [u8; 4] = [255, 0, 0, 0];
const CLEAR_BLUE: [u8; 4] = [0, 0, 255, 0];

fn rgba8(width: u32, height: u32, colors: &[[u8; 4]]) -> Vec<u8> {
    assert_eq!((width * height) as usize, colors.len());
    colors.concat()
}

#[test]
fn size_is_from_1_to_256() {
    for colors in [0, 257] {
        assert_eq!(
            Palette::new(vec![RED; colors]),
            Err(InputError::PaletteSize { colors })
        );
    }
    for colors in [1, 256] {
        assert_eq!(
            Palette::new(vec![RED; colors]).unwrap().colors().len(),
            colors
        );
    }
}

#[test]
fn all_256_indices_are_used() {
    let colors: Vec<[u8; 4]> = (0..=255).rev().map(|v| [v, 1, 2, 3]).collect();
    let samples = colors.concat();
    let image = ImageView::new(16, 16, ChannelLayout::Rgba, Samples::U8(&samples)).unwrap();
    let indices = Palette::new(colors).unwrap().indices(image).unwrap();
    assert_eq!(indices, (0..=255).collect::<Vec<u8>>());
}

#[test]
fn repeated_colors_give_the_lowest_index() {
    let palette = Palette::new([GRAY, RED, CLEAR_RED, RED, GRAY]).unwrap();
    let samples = rgba8(2, 2, &[RED, GRAY, CLEAR_RED, RED]);
    let image = ImageView::new(2, 2, ChannelLayout::Rgba, Samples::U8(&samples)).unwrap();
    assert_eq!(palette.indices(image), Ok(vec![1, 0, 2, 1]));
    assert_eq!(palette.colors().len(), 5);
}

#[test]
fn every_layout_is_mapped() {
    let palette = Palette::new([RED, GRAY, [9, 9, 9, 4]]).unwrap();
    for (layout, samples, expected) in [
        (ChannelLayout::Gray, vec![9, 9], [1, 1]),
        (ChannelLayout::GrayAlpha, vec![9, 4, 9, 255], [2, 1]),
        (ChannelLayout::Rgb, vec![255, 0, 0, 9, 9, 9], [0, 1]),
        (
            ChannelLayout::Rgba,
            vec![9, 9, 9, 4, 255, 0, 0, 255],
            [2, 0],
        ),
    ] {
        let image = ImageView::new(2, 1, layout, Samples::U8(&samples)).unwrap();
        assert_eq!(palette.indices(image), Ok(expected.to_vec()), "{layout:?}");

        let wide: Vec<u16> = samples.iter().map(|&v| u16::from(v) * 257).collect();
        let image = ImageView::new(2, 1, layout, Samples::U16(&wide)).unwrap();
        assert_eq!(palette.indices(image), Ok(expected.to_vec()), "{layout:?}");
    }
}

#[test]
fn first_missing_color_is_reported() {
    let palette = Palette::new([RED, CLEAR_RED]).unwrap();
    // Differs from a color of the palette only under full transparency.
    let samples = rgba8(3, 2, &[RED, RED, CLEAR_RED, RED, CLEAR_BLUE, GRAY]);
    let image = ImageView::new(3, 2, ChannelLayout::Rgba, Samples::U8(&samples)).unwrap();
    assert_eq!(
        palette.indices(image),
        Err(EncodeError::ColorNotInPalette {
            color: [0, 0, 255, 0],
            bit_depth: 8,
            x: 1,
            y: 1
        })
    );
}

#[test]
fn inexact_16_bit_color_is_missing() {
    let palette = Palette::new([GRAY]).unwrap();
    let samples = [9 * 257, 9 * 257 + 1];
    let image = ImageView::new(1, 2, ChannelLayout::Gray, Samples::U16(&samples)).unwrap();
    let near = 9 * 257 + 1;
    assert_eq!(
        palette.indices(image),
        Err(EncodeError::ColorNotInPalette {
            color: [near, near, near, u16::MAX],
            bit_depth: 16,
            x: 0,
            y: 1
        })
    );
}

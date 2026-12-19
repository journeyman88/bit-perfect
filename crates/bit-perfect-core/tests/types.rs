// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Images, options and errors.

#![allow(clippy::default_numeric_fallback)]

use bit_perfect_core::{
    ChannelLayout, Effort, EncodeError, EncodeOptions, FormatInfo, ImageView, InputError,
    MetadataKind, Preset, Samples,
};

const LAYOUTS: [(ChannelLayout, usize); 4] = [
    (ChannelLayout::Gray, 1),
    (ChannelLayout::GrayAlpha, 2),
    (ChannelLayout::Rgb, 3),
    (ChannelLayout::Rgba, 4),
];

#[test]
fn valid_images_are_not_copied() {
    for (layout, channels) in LAYOUTS {
        let bytes = vec![7_u8; 6 * channels];
        let image = ImageView::new(3, 2, layout, Samples::U8(&bytes)).unwrap();
        assert_eq!((image.width(), image.height()), (3, 2));
        assert_eq!(image.layout(), layout);
        assert_eq!(image.samples().bit_depth(), 8);
        let Samples::U8(samples) = image.samples() else {
            panic!("the depth changed");
        };
        assert!(std::ptr::eq(samples, bytes.as_slice()));

        let words = vec![7_u16; 6 * channels];
        let image = ImageView::new(3, 2, layout, Samples::U16(&words)).unwrap();
        assert_eq!(image.samples().bit_depth(), 16);
    }
}

#[test]
fn empty_images_are_rejected() {
    for (width, height) in [(0, 1), (1, 0), (0, 0)] {
        assert_eq!(
            ImageView::new(width, height, ChannelLayout::Gray, Samples::U8(&[])),
            Err(InputError::EmptyImage { width, height })
        );
    }
}

#[test]
fn wrong_sample_count_is_rejected() {
    for count in [11, 13] {
        let samples = vec![0; count];
        let error = ImageView::new(2, 2, ChannelLayout::Rgb, Samples::U8(&samples));
        assert_eq!(
            error,
            Err(InputError::SampleCount {
                expected: 12,
                actual: count as u64
            })
        );
    }
}

/// The same errors whatever the pointer width.
#[test]
fn huge_sizes_are_rejected() {
    let max = u32::MAX;
    assert_eq!(
        ImageView::new(max, max, ChannelLayout::Rgba, Samples::U8(&[0])),
        Err(InputError::ImageTooLarge {
            width: max,
            height: max
        })
    );
    // 2^32 samples: they would wrap to zero in 32 bits.
    assert_eq!(
        ImageView::new(1 << 16, 1 << 16, ChannelLayout::Gray, Samples::U8(&[])),
        Err(InputError::SampleCount {
            expected: 1 << 32,
            actual: 0
        })
    );
}

#[test]
fn effort_is_from_0_to_9() {
    for level in 0..=9 {
        assert_eq!(Effort::new(level).unwrap().level(), level);
    }
    for level in [10, 255] {
        assert_eq!(
            Effort::new(level),
            Err(InputError::EffortOutOfRange { level })
        );
    }
    assert_eq!((Effort::MIN.level(), Effort::MAX.level()), (0, 9));
}

#[test]
fn default_options() {
    let options = EncodeOptions::default();
    assert_eq!(options.effort.level(), 5);
    assert_eq!(options.preset, Preset::Generic);
    assert!(!options.single_thread);
    let explicit = EncodeOptions::default()
        .with_effort(Effort::new(5).unwrap())
        .with_preset(Preset::Generic)
        .with_single_thread(false);
    assert_eq!(options, explicit);
}

#[test]
fn images_over_the_limit_are_rejected() {
    let format = FormatInfo {
        name: "Test",
        extension: "test",
        media_type: "image/x-test",
        max_width: 3,
        max_height: 2,
    };
    let samples = [0; 12];
    let image = |width, height| {
        let count = (width * height) as usize;
        ImageView::new(
            width,
            height,
            ChannelLayout::Gray,
            Samples::U8(&samples[..count]),
        )
        .unwrap()
    };
    assert_eq!(format.check_size(image(3, 2)), Ok(()));
    for (width, height) in [(4, 2), (3, 3)] {
        assert_eq!(
            format.check_size(image(width, height)),
            Err(EncodeError::ImageTooLarge {
                width,
                height,
                max_width: 3,
                max_height: 2
            })
        );
    }
}

#[test]
fn messages_give_the_values() {
    for (message, expected) in [
        (
            InputError::EmptyImage {
                width: 0,
                height: 4,
            }
            .to_string(),
            "the image is empty: 0×4 pixels",
        ),
        (
            InputError::SampleCount {
                expected: 12,
                actual: 11,
            }
            .to_string(),
            "the image needs 12 samples, but 11 were given",
        ),
        (
            InputError::ImageTooLarge {
                width: 5,
                height: 6,
            }
            .to_string(),
            "the image is too large: 5×6 pixels",
        ),
        (
            InputError::EffortOutOfRange { level: 10 }.to_string(),
            "the effort must be from 0 to 9, not 10",
        ),
        (
            InputError::PaletteSize { colors: 257 }.to_string(),
            "a palette must have from 1 to 256 colors, not 257",
        ),
        (
            EncodeError::ImageTooLarge {
                width: 20000,
                height: 10,
                max_width: 16384,
                max_height: 16384,
            }
            .to_string(),
            "the image is 20000×10 pixels, but the format allows at most 16384×16384",
        ),
        (
            EncodeError::UnsupportedBitDepth {
                bit_depth: 16,
                max_bit_depth: 8,
            }
            .to_string(),
            "the format stores at most 8 bits per sample, and the 16-bit samples cannot be reduced exactly",
        ),
        (
            EncodeError::UnsupportedMetadata {
                kind: MetadataKind::IccProfile,
                reason: "it is for gray images",
            }
            .to_string(),
            "the ICC profile cannot be stored: it is for gray images",
        ),
        (
            EncodeError::ColorNotInPalette {
                color: [1, 2, 3, 4],
                bit_depth: 8,
                x: 5,
                y: 6,
            }
            .to_string(),
            "the 8-bit color (1, 2, 3, 4) of the pixel at (5, 6) is not in the palette",
        ),
        (
            EncodeError::ColorTypeMismatch {
                x: 5,
                y: 6,
                reason: "it is not opaque",
            }
            .to_string(),
            "the imposed color type cannot store the pixel at (5, 6): it is not opaque",
        ),
        (
            EncodeError::OutputTooLarge.to_string(),
            "the output is larger than the format allows",
        ),
    ] {
        assert_eq!(message, expected);
    }
}

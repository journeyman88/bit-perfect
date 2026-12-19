// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use std::error::Error;
use std::fmt;

use crate::MetadataKind;

/// Why an image, an option or a palette could not be created.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InputError {
    /// The width or the height is zero.
    EmptyImage { width: u32, height: u32 },
    /// The number of samples does not match the size of the image.
    SampleCount { expected: u64, actual: u64 },
    /// No machine can hold the samples of an image this large.
    ImageTooLarge { width: u32, height: u32 },
    /// The effort is greater than 9.
    EffortOutOfRange { level: u8 },
    /// The palette is empty or has more than 256 colors.
    PaletteSize { colors: usize },
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyImage { width, height } => {
                write!(f, "the image is empty: {width}×{height} pixels")
            }
            Self::SampleCount { expected, actual } => {
                write!(
                    f,
                    "the image needs {expected} samples, but {actual} were given"
                )
            }
            Self::ImageTooLarge { width, height } => {
                write!(f, "the image is too large: {width}×{height} pixels")
            }
            Self::EffortOutOfRange { level } => {
                write!(f, "the effort must be from 0 to 9, not {level}")
            }
            Self::PaletteSize { colors } => {
                write!(f, "a palette must have from 1 to 256 colors, not {colors}")
            }
        }
    }
}

impl Error for InputError {}

/// Why an image could not be encoded. The same type for every format.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EncodeError {
    /// The image is larger than the format can store.
    ImageTooLarge {
        width: u32,
        height: u32,
        max_width: u32,
        max_height: u32,
    },
    /// The samples have more bits than the format can store, and reducing them
    /// would lose information.
    UnsupportedBitDepth { bit_depth: u8, max_bit_depth: u8 },
    /// The metadata cannot be stored with this image in this format.
    UnsupportedMetadata {
        kind: MetadataKind,
        reason: &'static str,
    },
    /// A pixel has a color that the requested palette does not contain. It is
    /// the first such pixel in row order.
    ColorNotInPalette {
        /// Red, green, blue and alpha, in the bit depth of the image.
        color: [u16; 4],
        bit_depth: u8,
        x: u32,
        y: u32,
    },
    /// The color type imposed on the encoder cannot store a pixel exactly. It
    /// is the first such pixel in row order.
    ColorTypeMismatch {
        x: u32,
        y: u32,
        /// Such as "it is not opaque".
        reason: &'static str,
    },
    /// The output is larger than the format allows.
    OutputTooLarge,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ImageTooLarge {
                width,
                height,
                max_width,
                max_height,
            } => write!(
                f,
                "the image is {width}×{height} pixels, but the format allows at most {max_width}×{max_height}"
            ),
            Self::UnsupportedBitDepth {
                bit_depth,
                max_bit_depth,
            } => write!(
                f,
                "the format stores at most {max_bit_depth} bits per sample, and the {bit_depth}-bit samples cannot be reduced exactly"
            ),
            Self::UnsupportedMetadata { kind, reason } => {
                write!(f, "the {kind} cannot be stored: {reason}")
            }
            Self::ColorNotInPalette {
                color: [r, g, b, a],
                bit_depth,
                x,
                y,
            } => write!(
                f,
                "the {bit_depth}-bit color ({r}, {g}, {b}, {a}) of the pixel at ({x}, {y}) is not in the palette"
            ),
            Self::ColorTypeMismatch { x, y, reason } => write!(
                f,
                "the imposed color type cannot store the pixel at ({x}, {y}): {reason}"
            ),
            Self::OutputTooLarge => f.write_str("the output is larger than the format allows"),
        }
    }
}

impl Error for EncodeError {}

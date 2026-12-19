// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use crate::InputError;

/// The channels of each pixel, in the order they are stored.
///
/// Alpha is straight, not premultiplied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelLayout {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

impl ChannelLayout {
    /// Number of samples in a pixel.
    #[must_use]
    pub const fn channels(self) -> u8 {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }

    #[must_use]
    pub const fn has_alpha(self) -> bool {
        matches!(self, Self::GrayAlpha | Self::Rgba)
    }
}

/// The samples of an image: in rows from the top left, interleaved, without
/// padding.
///
/// 16-bit samples are integer values, so the byte order of the machine has no
/// effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Samples<'a> {
    U8(&'a [u8]),
    U16(&'a [u16]),
}

impl Samples<'_> {
    /// Number of samples.
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::U8(samples) => samples.len(),
            Self::U16(samples) => samples.len(),
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Bits in each sample: 8 or 16.
    #[must_use]
    pub const fn bit_depth(&self) -> u8 {
        match self {
            Self::U8(_) => 8,
            Self::U16(_) => 16,
        }
    }
}

/// A source image: borrowed samples whose number matches the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageView<'a> {
    width: u32,
    height: u32,
    layout: ChannelLayout,
    samples: Samples<'a>,
}

impl<'a> ImageView<'a> {
    /// Describes an image without copying its samples.
    ///
    /// # Errors
    ///
    /// If the width or the height is zero, or if the number of samples is not
    /// width × height × channels.
    pub fn new(
        width: u32,
        height: u32,
        layout: ChannelLayout,
        samples: Samples<'a>,
    ) -> Result<Self, InputError> {
        if width == 0 || height == 0 {
            return Err(InputError::EmptyImage { width, height });
        }
        // Computed and compared as u64, so the result is the same whatever
        // the pointer width.
        let expected = (u64::from(width) * u64::from(height))
            .checked_mul(u64::from(layout.channels()))
            .ok_or(InputError::ImageTooLarge { width, height })?;
        let actual = samples.len() as u64;
        if actual != expected {
            return Err(InputError::SampleCount { expected, actual });
        }
        Ok(Self {
            width,
            height,
            layout,
            samples,
        })
    }

    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    #[must_use]
    pub const fn layout(&self) -> ChannelLayout {
        self.layout
    }

    #[must_use]
    pub const fn samples(&self) -> Samples<'a> {
        self.samples
    }
}

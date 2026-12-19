// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Access to the source pixels, for every layout and depth.

use std::ops::Range;

/// A source sample.
pub trait Sample: Copy + Eq + Sync + Send {
    const ZERO: Self;
    const MAX: Self;

    /// The sample with the same intensity in 16 bits.
    fn wide(self) -> u16;

    /// The high byte.
    fn high(self) -> u8;

    /// True if the high byte is enough: 8 bits extend to 16 by repeating the
    /// byte.
    fn fits_8_bits(self) -> bool;
}

impl Sample for u8 {
    const ZERO: Self = 0;
    const MAX: Self = Self::MAX;

    fn wide(self) -> u16 {
        u16::from(self) * 257
    }

    fn high(self) -> u8 {
        self
    }

    fn fits_8_bits(self) -> bool {
        true
    }
}

impl Sample for u16 {
    const ZERO: Self = 0;
    const MAX: Self = Self::MAX;

    fn wide(self) -> u16 {
        self
    }

    fn high(self) -> u8 {
        self.to_be_bytes()[0]
    }

    fn fits_8_bits(self) -> bool {
        let [high, low] = self.to_be_bytes();
        high == low
    }
}

/// The red, green, blue and alpha of a pixel with any number of channels.
#[inline]
#[must_use]
pub fn rgba<T: Sample, const C: usize>(pixel: &[T; C]) -> [T; 4] {
    match C {
        1 => [pixel[0], pixel[0], pixel[0], T::MAX],
        2 => [pixel[0], pixel[0], pixel[0], pixel[1]],
        3 => [pixel[0], pixel[1], pixel[2], T::MAX],
        _ => [pixel[0], pixel[1], pixel[2], pixel[3]],
    }
}

/// Calls a function that is generic over the sample and the number of
/// channels with the pixels of an image, followed by other arguments.
#[macro_export]
#[doc(hidden)]
macro_rules! with_pixels {
    ($image:expr, $function:ident($($argument:expr),*)) => {
        match ($image.samples(), $image.layout()) {
            ($crate::Samples::U8(s), $crate::ChannelLayout::Gray) => $function(s.as_chunks::<1>().0, $($argument),*),
            ($crate::Samples::U8(s), $crate::ChannelLayout::GrayAlpha) => $function(s.as_chunks::<2>().0, $($argument),*),
            ($crate::Samples::U8(s), $crate::ChannelLayout::Rgb) => $function(s.as_chunks::<3>().0, $($argument),*),
            ($crate::Samples::U8(s), $crate::ChannelLayout::Rgba) => $function(s.as_chunks::<4>().0, $($argument),*),
            ($crate::Samples::U16(s), $crate::ChannelLayout::Gray) => $function(s.as_chunks::<1>().0, $($argument),*),
            ($crate::Samples::U16(s), $crate::ChannelLayout::GrayAlpha) => $function(s.as_chunks::<2>().0, $($argument),*),
            ($crate::Samples::U16(s), $crate::ChannelLayout::Rgb) => $function(s.as_chunks::<3>().0, $($argument),*),
            ($crate::Samples::U16(s), $crate::ChannelLayout::Rgba) => $function(s.as_chunks::<4>().0, $($argument),*),
        }
    };
}
pub use with_pixels;

/// Divides `count` items of `size` bytes into ranges of about 256 KiB, to
/// work on in parallel.
#[must_use]
pub fn groups(count: usize, size: usize) -> Vec<Range<usize>> {
    let step = ((256 << 10_u32) / size.max(1)).max(1);
    (0..count)
        .step_by(step)
        .map(|start| start..count.min(start.saturating_add(step)))
        .collect()
}

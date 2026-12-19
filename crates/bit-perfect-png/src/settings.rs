// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What a file can declare about its samples, besides the metadata common to
//! every format.

use std::error::Error;
use std::fmt;

/// The largest density: 2^31 - 1.
const MAX_DENSITY: u32 = u32::MAX >> 1_u32;

/// How many pixels an image has for each unit of length, horizontally and
/// vertically. Written in `pHYs`.
///
/// ```
/// use bit_perfect_png::PixelDensity;
///
/// let density = PixelDensity::per_inch(300)?;
/// assert_eq!(density, PixelDensity::per_meter(11811, 11811)?);
/// # Ok::<(), bit_perfect_png::InvalidDensity>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelDensity {
    x: u32,
    y: u32,
    in_meters: bool,
}

impl PixelDensity {
    /// # Errors
    ///
    /// If a value is not from 1 to 2147483647.
    pub fn per_meter(x: u32, y: u32) -> Result<Self, InvalidDensity> {
        Self::new(x, y, true)
    }

    /// The same density in both directions, converted to the nearest number of
    /// pixels per meter, halves up: 300 gives 11811.
    ///
    /// # Errors
    ///
    /// If the result is not from 1 to 2147483647.
    pub fn per_inch(pixels: u32) -> Result<Self, InvalidDensity> {
        // An inch is exactly 0.0254 meters.
        let per_meter = (u64::from(pixels) * 10000 + 127) / 254;
        let per_meter = u32::try_from(per_meter).map_err(|_| InvalidDensity)?;
        Self::per_meter(per_meter, per_meter)
    }

    /// Only the shape of the pixels, without a unit: with `x` = 2 and `y` = 1
    /// a pixel is twice as high as it is wide.
    ///
    /// # Errors
    ///
    /// If a value is not from 1 to 2147483647.
    pub fn ratio(x: u32, y: u32) -> Result<Self, InvalidDensity> {
        Self::new(x, y, false)
    }

    fn new(x: u32, y: u32, in_meters: bool) -> Result<Self, InvalidDensity> {
        let valid = 1..=MAX_DENSITY;
        if !valid.contains(&x) || !valid.contains(&y) {
            return Err(InvalidDensity);
        }
        Ok(Self { x, y, in_meters })
    }

    /// The content of `pHYs`.
    pub(crate) fn chunk(self) -> [u8; 9] {
        let [x1, x2, x3, x4] = self.x.to_be_bytes();
        let [y1, y2, y3, y4] = self.y.to_be_bytes();
        [x1, x2, x3, x4, y1, y2, y3, y4, u8::from(self.in_meters)]
    }
}

/// A [`PixelDensity`] that PNG cannot store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDensity;

impl fmt::Display for InvalidDensity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a pixel density must be from 1 to {MAX_DENSITY}")
    }
}

impl Error for InvalidDensity {}

/// The color space of the samples, declared without a profile. The samples
/// are never converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorSpace {
    /// Written in `sRGB`. It cannot be in a file with an ICC profile.
    Srgb(RenderingIntent),
    /// The code points of ITU-T H.273, written in `cICP`. They are not
    /// checked.
    ///
    /// For example, primaries 9 and transfer 16 are the BT.2100 color space
    /// with the PQ function, for HDR images.
    Cicp {
        primaries: u8,
        transfer: u8,
        /// False for the narrow range of video.
        full_range: bool,
    },
}

/// What to preserve when the colors are converted to those of a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RenderingIntent {
    /// The look, as for photographs.
    #[default]
    Perceptual,
    /// The colors that the device has, relative to its white.
    RelativeColorimetric,
    /// Saturation, as for charts.
    Saturation,
    /// The colors that the device has, as they were on the original white.
    AbsoluteColorimetric,
}

impl RenderingIntent {
    /// The number in `sRGB`.
    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Perceptual => 0,
            Self::RelativeColorimetric => 1,
            Self::Saturation => 2,
            Self::AbsoluteColorimetric => 3,
        }
    }
}

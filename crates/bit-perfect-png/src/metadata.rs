// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks on metadata, and its chunks.

use bit_perfect_core::deflate::{DeflateOptions, zlib};
use bit_perfect_core::primitives::metadata::{ProfileSpace, check_exif_and_xmp, profile_space};
use bit_perfect_core::{EncodeError, Metadata, PayloadColor};

pub use bit_perfect_core::primitives::metadata::profile_error;

use crate::form::Allowed;

/// Checks everything that does not depend on the pixels, and returns the color
/// types that the file may use.
pub fn check(metadata: &Metadata<'_>) -> Result<Allowed, EncodeError> {
    check_exif_and_xmp(metadata)?;
    let Some(profile) = metadata.icc_profile else {
        return Ok(Allowed::Any);
    };
    match profile_space(profile)? {
        ProfileSpace::Rgb => Ok(Allowed::Color),
        ProfileSpace::Gray => Ok(Allowed::Gray),
        ProfileSpace::Other => Err(profile_error("PNG allows only RGB and gray profiles")),
    }
}

/// Checks that a profile suits an imposed color type.
pub fn check_imposed(allowed: Allowed, color: &PayloadColor) -> Result<(), EncodeError> {
    let is_gray = matches!(color, PayloadColor::Gray { .. } | PayloadColor::GrayAlpha);
    match allowed {
        Allowed::Gray if !is_gray => Err(profile_error(
            "a gray profile does not suit the imposed color type",
        )),
        Allowed::Color if is_gray => Err(profile_error(
            "an RGB profile does not suit the imposed color type",
        )),
        _ => Ok(()),
    }
}

/// The content of `iCCP`.
pub fn profile_chunk(profile: &[u8], options: &DeflateOptions) -> Vec<u8> {
    // The name is mandatory. The last byte is the only compression method.
    let mut data = b"ICC profile\0\0".to_vec();
    data.extend(zlib(profile, options));
    data
}

/// The content of `iTXt` with an XMP packet. It is not compressed, so that
/// programs can find it without decoding the file.
pub fn xmp_chunk(xmp: &[u8]) -> Vec<u8> {
    // After the keyword: not compressed, method 0, no language and no
    // translated keyword.
    let mut data = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    data.extend(xmp);
    data
}

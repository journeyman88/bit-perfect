// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks on metadata, and its chunks.

use bit_perfect_core::deflate::{DeflateOptions, zlib};
use bit_perfect_core::{EncodeError, Metadata, MetadataKind, PayloadColor};

use crate::form::Allowed;

/// Header and number of tags.
const MIN_PROFILE_LENGTH: usize = 132;

fn error(kind: MetadataKind, reason: &'static str) -> EncodeError {
    EncodeError::UnsupportedMetadata { kind, reason }
}

pub fn profile_error(reason: &'static str) -> EncodeError {
    error(MetadataKind::IccProfile, reason)
}

/// Checks everything that does not depend on the pixels, and returns the color
/// types that the file may use.
pub fn check(metadata: &Metadata<'_>) -> Result<Allowed, EncodeError> {
    if let Some(exif) = metadata.exif
        && !exif.starts_with(b"II*\0")
        && !exif.starts_with(b"MM\0*")
    {
        let reason = "it does not start with a TIFF header";
        return Err(error(MetadataKind::Exif, reason));
    }
    if let Some(xmp) = metadata.xmp {
        if std::str::from_utf8(xmp).is_err() {
            return Err(error(MetadataKind::Xmp, "it is not UTF-8 text"));
        }
        if xmp.contains(&0) {
            return Err(error(MetadataKind::Xmp, "it contains a null character"));
        }
    }
    metadata.icc_profile.map_or(Ok(Allowed::Any), check_profile)
}

fn check_profile(profile: &[u8]) -> Result<Allowed, EncodeError> {
    let declared = profile
        .first_chunk()
        .map_or(0, |length| u32::from_be_bytes(*length));
    if profile.len() < MIN_PROFILE_LENGTH
        || profile.len() as u64 != u64::from(declared)
        || &profile[36..40] != b"acsp"
    {
        return Err(profile_error("it is not a valid profile"));
    }
    match &profile[16..20] {
        b"RGB " => Ok(Allowed::Color),
        b"GRAY" => Ok(Allowed::Gray),
        _ => Err(profile_error("PNG allows only RGB and gray profiles")),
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

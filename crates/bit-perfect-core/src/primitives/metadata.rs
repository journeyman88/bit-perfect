// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks on metadata that do not depend on the format.

use crate::{EncodeError, Metadata, MetadataKind};

/// Header and number of tags.
const MIN_PROFILE_LENGTH: usize = 132;

fn error(kind: MetadataKind, reason: &'static str) -> EncodeError {
    EncodeError::UnsupportedMetadata { kind, reason }
}

#[must_use]
pub fn profile_error(reason: &'static str) -> EncodeError {
    error(MetadataKind::IccProfile, reason)
}

/// # Errors
///
/// [`EncodeError::UnsupportedMetadata`] for what cannot be EXIF or XMP.
pub fn check_exif_and_xmp(metadata: &Metadata<'_>) -> Result<(), EncodeError> {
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
    Ok(())
}

/// The colors that an ICC profile describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSpace {
    Rgb,
    Gray,
    /// Such as CMYK.
    Other,
}

/// Reads the header of an ICC profile.
///
/// # Errors
///
/// [`EncodeError::UnsupportedMetadata`] if it is not a profile.
pub fn profile_space(profile: &[u8]) -> Result<ProfileSpace, EncodeError> {
    let declared = profile
        .first_chunk()
        .map_or(0, |length| u32::from_be_bytes(*length));
    if profile.len() < MIN_PROFILE_LENGTH
        || profile.len() as u64 != u64::from(declared)
        || &profile[36..40] != b"acsp"
    {
        return Err(profile_error("it is not a valid profile"));
    }
    Ok(match &profile[16..20] {
        b"RGB " => ProfileSpace::Rgb,
        b"GRAY" => ProfileSpace::Gray,
        _ => ProfileSpace::Other,
    })
}

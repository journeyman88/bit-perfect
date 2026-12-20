// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks on metadata.

use bit_perfect_core::primitives::metadata::{
    ProfileSpace, check_exif_and_xmp, profile_error, profile_space,
};
use bit_perfect_core::{EncodeError, Metadata};

/// Checks everything that does not depend on the image, and tells which
/// colors the profile describes.
///
/// # Errors
///
/// [`EncodeError::UnsupportedMetadata`].
pub fn check(metadata: &Metadata<'_>) -> Result<Option<ProfileSpace>, EncodeError> {
    check_exif_and_xmp(metadata)?;
    let Some(profile) = metadata.icc_profile else {
        return Ok(None);
    };
    let space = profile_space(profile)?;
    if space == ProfileSpace::Other {
        return Err(profile_error("it is neither RGB nor gray"));
    }
    if has_tables(profile)? {
        let reason = "it has lookup tables, which JP2 files do not allow";
        return Err(profile_error(reason));
    }
    Ok(Some(space))
}

/// True if the profile converts colors with tables (the tags `A2B0`, `A2B1`
/// and `A2B2`), not only with curves and a matrix.
fn has_tables(profile: &[u8]) -> Result<bool, EncodeError> {
    const HEADER: usize = 128;
    let (count, tags) = profile[HEADER..]
        .split_first_chunk()
        .ok_or_else(|| profile_error("it is not a valid profile"))?;
    let count = u32::from_be_bytes(*count) as usize;
    let (tags, _) = tags.as_chunks::<12>();
    let tags = tags
        .get(..count)
        .ok_or_else(|| profile_error("it is not a valid profile"))?;
    Ok(tags.iter().any(|tag| tag.starts_with(b"A2B")))
}

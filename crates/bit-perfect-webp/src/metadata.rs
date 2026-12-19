// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks on metadata.

use bit_perfect_core::primitives::metadata::{
    ProfileSpace, check_exif_and_xmp, profile_error, profile_space,
};
use bit_perfect_core::{EncodeError, Metadata};

/// Checks that a file with these pixels can have this metadata.
///
/// # Errors
///
/// [`EncodeError::UnsupportedMetadata`] if it cannot.
pub fn check(metadata: &Metadata<'_>, is_gray: impl FnOnce() -> bool) -> Result<(), EncodeError> {
    check_exif_and_xmp(metadata)?;
    let Some(profile) = metadata.icc_profile else {
        return Ok(());
    };
    match profile_space(profile)? {
        ProfileSpace::Rgb => Ok(()),
        ProfileSpace::Gray if is_gray() => Ok(()),
        ProfileSpace::Gray => Err(profile_error(
            "a gray profile does not suit an image with colors",
        )),
        ProfileSpace::Other => Err(profile_error("WebP allows only RGB and gray profiles")),
    }
}

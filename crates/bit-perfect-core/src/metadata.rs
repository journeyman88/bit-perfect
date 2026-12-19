// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use std::fmt;

/// Metadata to store in a file, unchanged. Nothing by default.
///
/// The contents are not checked or applied: an ICC profile does not convert
/// any color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Metadata<'a> {
    pub icc_profile: Option<&'a [u8]>,
    /// The EXIF block, starting from its TIFF header.
    pub exif: Option<&'a [u8]>,
    /// The XMP packet, in UTF-8.
    pub xmp: Option<&'a [u8]>,
}

impl<'a> Metadata<'a> {
    #[must_use]
    pub const fn with_icc_profile(mut self, icc_profile: &'a [u8]) -> Self {
        self.icc_profile = Some(icc_profile);
        self
    }

    #[must_use]
    pub const fn with_exif(mut self, exif: &'a [u8]) -> Self {
        self.exif = Some(exif);
        self
    }

    #[must_use]
    pub const fn with_xmp(mut self, xmp: &'a [u8]) -> Self {
        self.xmp = Some(xmp);
        self
    }
}

/// A kind of [`Metadata`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MetadataKind {
    IccProfile,
    Exif,
    Xmp,
}

impl fmt::Display for MetadataKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::IccProfile => "ICC profile",
            Self::Exif => "EXIF block",
            Self::Xmp => "XMP packet",
        })
    }
}

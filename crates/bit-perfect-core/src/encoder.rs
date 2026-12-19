// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use crate::{EncodeError, EncodeOptions, ImageView, Metadata};

/// An encoder of one image format.
///
/// Every encoder keeps two promises:
///
/// - **Bit-exact**: the same version of the library, image, metadata, options
///   and settings of the encoder give the same result on every machine.
///   [`EncodeOptions::single_thread`] never changes it.
/// - **Lossless**: the output gives back exactly the source samples, including
///   the color of fully transparent pixels. What cannot be stored exactly is
///   an error.
///
/// Settings that only some formats have are part of the encoder value, so an
/// encoder that has them works as `Box<dyn ImageEncoder>` like any other.
pub trait ImageEncoder: Send + Sync {
    /// The format this encoder writes, and its limits.
    fn format(&self) -> FormatInfo;

    /// Encodes `image` as a complete file: the container, the payload and
    /// `metadata`.
    ///
    /// # Errors
    ///
    /// If the format cannot store the image or the metadata exactly.
    fn encode(
        &self,
        image: ImageView<'_>,
        metadata: &Metadata<'_>,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, EncodeError>;

    /// Encodes only the compressed content of `image`, without the container,
    /// together with what is needed to build a file around it. The
    /// documentation of each encoder says what its payload is.
    ///
    /// These are the same bytes that the file from [`encode`](Self::encode)
    /// contains, unless an ICC profile is stored there: a profile can limit
    /// the color types the file may use.
    ///
    /// The payload has no metadata: storing it is up to the caller.
    ///
    /// # Errors
    ///
    /// If the format cannot store the image exactly.
    fn encode_payload(
        &self,
        image: ImageView<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError>;
}

/// What a format is called and how large its images can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatInfo {
    /// Such as `PNG`.
    pub name: &'static str,
    /// Such as `png`, without the dot.
    pub extension: &'static str,
    /// Such as `image/png`.
    pub media_type: &'static str,
    pub max_width: u32,
    pub max_height: u32,
}

impl FormatInfo {
    /// Checks that the format can store an image as large as `image`.
    ///
    /// # Errors
    ///
    /// [`EncodeError::ImageTooLarge`] if it cannot.
    pub fn check_size(&self, image: ImageView<'_>) -> Result<(), EncodeError> {
        if image.width() > self.max_width || image.height() > self.max_height {
            return Err(EncodeError::ImageTooLarge {
                width: image.width(),
                height: image.height(),
                max_width: self.max_width,
                max_height: self.max_height,
            });
        }
        Ok(())
    }
}

/// The compressed content of an image and its description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedPayload {
    pub data: Vec<u8>,
    pub layout: PayloadLayout,
}

/// What a container must say about a payload. It describes the image as the
/// encoder stored it, which may be a smaller form than the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadLayout {
    pub width: u32,
    pub height: u32,
    /// Bits in each sample or, if the payload is indexed, in each index.
    pub bit_depth: u8,
    pub color: PayloadColor,
}

/// The meaning of the samples of a payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayloadColor {
    Gray {
        /// The gray level whose pixels are all fully transparent.
        transparent: Option<u16>,
    },
    GrayAlpha,
    Rgb {
        /// The color whose pixels are all fully transparent.
        transparent: Option<[u16; 3]>,
    },
    Rgba,
    /// Indices into a palette that is not in the payload. A payload that
    /// contains its own palette is `Rgb` or `Rgba`.
    Indexed {
        palette: Vec<[u8; 4]>,
    },
}

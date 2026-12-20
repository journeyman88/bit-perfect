// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, FormatInfo, ImageEncoder, ImageView, Metadata,
    Palette,
};

use crate::{container, metadata, search};

/// Writes JPEG 2000 images without losses, as JP2 files.
///
/// Samples of 8 and 16 bits are stored as they are, or in a smaller form when
/// it is exact: gray, no alpha, fewer bits, or a palette.
///
/// The payload is the codestream, which is also a file of its own, usually
/// with extension `j2k`. Its components are in the order gray or red, green
/// and blue, and then alpha; or it has only the indices into a palette. The
/// codestream alone does not tell which component is alpha, nor the color
/// space, nor the palette: they are in the layout.
///
/// Some programs do not support JP2 files with a palette. The encoder chooses
/// one only if it makes the file smaller.
///
/// ```
/// use bit_perfect_core::{ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples};
/// use bit_perfect_jpeg2000::Jpeg2000Encoder;
///
/// let samples = [0, 0, 0, 65535, 4660, 22136];
/// let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U16(&samples))?;
/// let options = EncodeOptions::default();
/// let file = Jpeg2000Encoder::new().encode(image, &Metadata::default(), &options)?;
/// assert!(file.starts_with(b"\0\0\0\x0cjP  \r\n\x87\n"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Jpeg2000Encoder {
    palette: Option<Palette>,
}

impl Jpeg2000Encoder {
    /// An encoder that chooses how to store the image.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores the images as indices into this palette, which is written whole
    /// and in this order. An image with a color that is not in the palette
    /// gives [`EncodeError::ColorNotInPalette`].
    ///
    /// The palette is in the header of the file, not in the payload. Some
    /// programs do not support it.
    #[must_use]
    pub fn with_palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// The payload, if the image can have this metadata.
    fn payload(
        &self,
        image: ImageView<'_>,
        metadata: &Metadata<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError> {
        self.format().check_size(image)?;
        let profile = metadata::check(metadata)?;
        search::encode(image, profile, self.palette.as_ref(), options)
    }
}

impl ImageEncoder for Jpeg2000Encoder {
    fn format(&self) -> FormatInfo {
        FormatInfo {
            name: "JPEG 2000",
            extension: "jp2",
            media_type: "image/jp2",
            max_width: u32::MAX,
            max_height: u32::MAX,
        }
    }

    /// An ICC profile is stored as a restricted profile, the only kind that
    /// JP2 files allow: gray, or RGB with curves and a matrix. A profile with
    /// lookup tables gives an error. With an RGB profile the image is stored
    /// as RGB or with a palette; a gray one needs gray pixels, and
    /// excludes a requested palette.
    ///
    /// XMP is in the UUID box defined by Adobe. The standard has no place for
    /// EXIF: it is in the UUID box `JpgTiffExif->JP2`, a convention that other
    /// programs follow.
    fn encode(
        &self,
        image: ImageView<'_>,
        metadata: &Metadata<'_>,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, EncodeError> {
        let EncodedPayload { data, layout } = self.payload(image, metadata, options)?;
        Ok(container::file(&data, &layout, metadata))
    }

    fn encode_payload(
        &self,
        image: ImageView<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError> {
        self.payload(image, &Metadata::default(), options)
    }
}

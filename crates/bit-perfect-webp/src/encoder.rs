// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, FormatInfo, ImageEncoder, ImageView, Metadata,
    Palette, PayloadColor,
};

use crate::source::Source;
use crate::{container, metadata, search};

/// Writes still WebP images without losses.
///
/// WebP has 8 bits per sample. An image with 16 is accepted only if the
/// reduction is exact, that is if every sample is a multiple of 257.
///
/// The payload is the content of the `VP8L` chunk. Its pixels are always
/// RGB or RGBA, also if the source is gray or if there is a palette, which is
/// in the payload.
///
/// ```
/// use bit_perfect_core::{ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples};
/// use bit_perfect_webp::WebpEncoder;
///
/// let samples = [0, 0, 0, 255, 255, 255];
/// let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U8(&samples))?;
/// let options = EncodeOptions::default();
/// let file = WebpEncoder::new().encode(image, &Metadata::default(), &options)?;
/// assert!(file.starts_with(b"RIFF"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WebpEncoder {
    palette: Option<Palette>,
}

impl WebpEncoder {
    /// An encoder that chooses how to store the image.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores the images as indices into this palette, which is written whole
    /// and in this order. An image with a color that is not in the palette
    /// gives [`EncodeError::ColorNotInPalette`].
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
        let source = Source::new(image, options.single_thread)?;
        metadata::check(metadata, || source.gray)?;
        search::encode(image, &source, self.palette.as_ref(), options)
    }
}

impl ImageEncoder for WebpEncoder {
    fn format(&self) -> FormatInfo {
        FormatInfo {
            name: "WebP",
            extension: "webp",
            media_type: "image/webp",
            max_width: 16384,
            max_height: 16384,
        }
    }

    /// Metadata is stored in the chunks `ICCP`, `EXIF` and `XMP `.
    ///
    /// A gray ICC profile needs an image whose pixels are all gray. They are
    /// stored as RGB, the only form of the format, so some readers cannot
    /// apply such a profile.
    fn encode(
        &self,
        image: ImageView<'_>,
        metadata: &Metadata<'_>,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, EncodeError> {
        let EncodedPayload { data, layout } = self.payload(image, metadata, options)?;
        let has_alpha = layout.color == PayloadColor::Rgba;
        container::file(&data, (layout.width, layout.height), has_alpha, metadata)
    }

    fn encode_payload(
        &self,
        image: ImageView<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError> {
        self.payload(image, &Metadata::default(), options)
    }
}

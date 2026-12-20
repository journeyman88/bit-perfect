// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, FormatInfo, ImageEncoder, ImageView, Metadata,
    MetadataKind, PayloadColor, PayloadLayout,
};

use crate::chunks::{self, Chunks};

const END: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 1];

/// The color space that a file declares. It is only information for the
/// reader: the pixels do not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ColorSpace {
    /// sRGB, with linear alpha.
    #[default]
    Srgb,
    /// All the channels are linear.
    Linear,
}

/// Writes QOI images.
///
/// QOI is made for speed and simple decoders: PNG and WebP give smaller files.
/// Effort and preset have no effect: the files are those of the reference
/// implementation, and the format leaves nothing to gain by more work.
///
/// QOI has 8 bits per sample. An image with 16 is accepted only if the
/// reduction is exact, that is if every sample is a multiple of 257. There is no
/// place for metadata, so any is an error.
///
/// The format allows any width and height of 32 bits, and so does this
/// encoder. The reference implementation and others refuse images of about 400
/// million pixels or more.
///
/// The payload is the sequence of chunks, without the header of 14 bytes and the
/// end marker of 8.
///
/// ```
/// use bit_perfect_core::{ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples};
/// use bit_perfect_qoi::QoiEncoder;
///
/// let samples = [0, 0, 0, 255, 255, 255];
/// let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U8(&samples))?;
/// let options = EncodeOptions::default();
/// let file = QoiEncoder::new().encode(image, &Metadata::default(), &options)?;
/// assert!(file.starts_with(b"qoif"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QoiEncoder {
    color_space: ColorSpace,
}

impl QoiEncoder {
    /// An encoder that declares sRGB.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares this color space. The payload does not depend on it.
    #[must_use]
    pub const fn with_color_space(mut self, color_space: ColorSpace) -> Self {
        self.color_space = color_space;
        self
    }
}

fn refuse(metadata: &Metadata<'_>) -> Result<(), EncodeError> {
    for (kind, data) in [
        (MetadataKind::IccProfile, metadata.icc_profile),
        (MetadataKind::Exif, metadata.exif),
        (MetadataKind::Xmp, metadata.xmp),
    ] {
        if data.is_some() {
            return Err(EncodeError::UnsupportedMetadata {
                kind,
                reason: "QOI files have no place for it",
            });
        }
    }
    Ok(())
}

impl ImageEncoder for QoiEncoder {
    fn format(&self) -> FormatInfo {
        FormatInfo {
            name: "QOI",
            extension: "qoi",
            media_type: "image/qoi",
            max_width: u32::MAX,
            max_height: u32::MAX,
        }
    }

    /// Any metadata is an error, because the format cannot store it.
    fn encode(
        &self,
        image: ImageView<'_>,
        metadata: &Metadata<'_>,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, EncodeError> {
        refuse(metadata)?;
        let Chunks { data, opaque } = chunks::encode(image, options.single_thread)?;
        let mut file = Vec::with_capacity(data.len() + 22);
        file.extend(b"qoif");
        file.extend(image.width().to_be_bytes());
        file.extend(image.height().to_be_bytes());
        file.push(if opaque { 3 } else { 4 });
        file.push(match self.color_space {
            ColorSpace::Srgb => 0,
            ColorSpace::Linear => 1,
        });
        file.extend(data);
        file.extend(END);
        Ok(file)
    }

    fn encode_payload(
        &self,
        image: ImageView<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError> {
        let Chunks { data, opaque } = chunks::encode(image, options.single_thread)?;
        Ok(EncodedPayload {
            data,
            layout: PayloadLayout {
                width: image.width(),
                height: image.height(),
                bit_depth: 8,
                color: if opaque {
                    PayloadColor::Rgb { transparent: None }
                } else {
                    PayloadColor::Rgba
                },
            },
        })
    }
}

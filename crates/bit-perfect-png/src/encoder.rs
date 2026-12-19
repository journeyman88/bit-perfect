// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use bit_perfect_core::deflate::DeflateOptions;
use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, FormatInfo, ImageEncoder, ImageView, Metadata,
    Palette,
};

use crate::chunk::{ChunkWriter, MAX_CHUNK_LENGTH};
use crate::color::PngColor;
use crate::form::Allowed;
use crate::settings::{ColorSpace, PixelDensity};
use crate::{metadata, search};

/// Writes still PNG images, without interlacing.
///
/// It accepts every [`ImageView`] and, by default, stores it in the smallest
/// form that is exact: fewer bits, gray, no alpha, or a palette.
///
/// The payload is the zlib stream that a file has in its `IDAT` chunks, joined.
/// Its layout has the values for `IHDR`, `PLTE` and `tRNS`.
///
/// ```
/// use bit_perfect_core::{ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples};
/// use bit_perfect_png::{PixelDensity, PngColor, PngEncoder};
///
/// let samples = [0, 0, 0, 255, 255, 255];
/// let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U8(&samples))?;
/// let options = EncodeOptions::default();
///
/// let file = PngEncoder::new().encode(image, &Metadata::default(), &options)?;
/// assert!(file.starts_with(b"\x89PNG"));
///
/// // The same pixels as 8-bit RGBA, for a reader that needs it.
/// let encoder = PngEncoder::new()
///     .with_color(PngColor::Rgba8)
///     .with_density(PixelDensity::per_inch(300)?);
/// let payload = encoder.encode_payload(image, &options)?;
/// assert_eq!(payload.layout.bit_depth, 8);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PngEncoder {
    color: PngColor,
    density: Option<PixelDensity>,
    color_space: Option<ColorSpace>,
}

impl PngEncoder {
    /// An encoder that chooses the form of the image and declares nothing
    /// about its samples.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Imposes the form in which images are stored.
    #[must_use]
    pub fn with_color(mut self, color: PngColor) -> Self {
        self.color = color;
        self
    }

    /// Imposes a palette: the same as [`with_color`](Self::with_color) with
    /// [`PngColor::Indexed`].
    #[must_use]
    pub fn with_palette(self, palette: Palette) -> Self {
        self.with_color(PngColor::Indexed(palette))
    }

    /// Declares the pixel density in every file.
    #[must_use]
    pub fn with_density(mut self, density: PixelDensity) -> Self {
        self.density = Some(density);
        self
    }

    /// Declares the color space of the samples in every file. The last call
    /// replaces the others.
    #[must_use]
    pub fn with_color_space(mut self, color_space: ColorSpace) -> Self {
        self.color_space = Some(color_space);
        self
    }
}

impl ImageEncoder for PngEncoder {
    fn format(&self) -> FormatInfo {
        FormatInfo {
            name: "PNG",
            extension: "png",
            media_type: "image/png",
            max_width: u32::MAX >> 1_u32,
            max_height: u32::MAX >> 1_u32,
        }
    }

    /// Metadata is stored in `iCCP`, `eXIf` and `iTXt`. An ICC profile limits
    /// the color types: a gray one needs gray pixels, and with an RGB one gray
    /// pixels are stored as colors.
    fn encode(
        &self,
        image: ImageView<'_>,
        metadata: &Metadata<'_>,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, EncodeError> {
        self.format().check_size(image)?;
        let allowed = metadata::check(metadata)?;
        if metadata.icc_profile.is_some() && matches!(self.color_space, Some(ColorSpace::Srgb(_))) {
            return Err(metadata::profile_error(
                "PNG does not allow a profile together with sRGB",
            ));
        }
        let EncodedPayload { data, layout } = search::encode(image, &self.color, allowed, options)?;

        let parts = [metadata.icc_profile, metadata.exif, metadata.xmp];
        let capacity = parts
            .iter()
            .flatten()
            .fold(data.len(), |sum, part| sum.saturating_add(part.len()));
        let mut file = ChunkWriter::new(capacity.saturating_add(2048));
        file.header(&layout)?;
        match self.color_space {
            Some(ColorSpace::Srgb(intent)) => file.chunk(*b"sRGB", &[intent.code()])?,
            Some(ColorSpace::Cicp {
                primaries,
                transfer,
                full_range,
            }) => {
                // PNG allows only RGB, whose matrix coefficients are 0.
                let data = [primaries, transfer, 0, u8::from(full_range)];
                file.chunk(*b"cICP", &data)?;
            }
            None => {}
        }
        if let Some(profile) = metadata.icc_profile {
            let deflate = DeflateOptions::default()
                .with_effort(options.effort)
                .with_single_thread(options.single_thread);
            file.chunk(*b"iCCP", &metadata::profile_chunk(profile, &deflate))?;
        }
        file.colors(&layout.color)?;
        if let Some(density) = self.density {
            file.chunk(*b"pHYs", &density.chunk())?;
        }
        if let Some(exif) = metadata.exif {
            file.chunk(*b"eXIf", exif)?;
        }
        if let Some(xmp) = metadata.xmp {
            file.chunk(*b"iTXt", &metadata::xmp_chunk(xmp))?;
        }
        file.image_data(&data, MAX_CHUNK_LENGTH)?;
        file.finish()
    }

    fn encode_payload(
        &self,
        image: ImageView<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError> {
        self.format().check_size(image)?;
        search::encode(image, &self.color, Allowed::Any, options)
    }
}

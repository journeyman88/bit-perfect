// SPDX-License-Identifier: Apache-2.0

//! Lossless image encoders whose output is identical on every machine.
//!
//! Every format implements [`ImageEncoder`], so the code that uses one does
//! not depend on which it is:
//!
//! ```
//! use bit_perfect::{
//!     ChannelLayout, Effort, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples,
//! };
//!
//! /// Encodes an RGBA image, 8 bits per sample, as a complete file.
//! fn to_file(
//!     encoder: &dyn ImageEncoder,
//!     width: u32,
//!     height: u32,
//!     rgba: &[u8],
//! ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
//!     let image = ImageView::new(width, height, ChannelLayout::Rgba, Samples::U8(rgba))?;
//!     let options = EncodeOptions::default().with_effort(Effort::new(7)?);
//!     Ok(encoder.encode(image, &Metadata::default(), &options)?)
//! }
//! ```
//!
//! No encoder is available yet.

pub use bit_perfect_core::{
    ChannelLayout, Effort, EncodeError, EncodeOptions, EncodedPayload, FormatInfo, ImageEncoder,
    ImageView, InputError, Metadata, MetadataKind, Palette, PayloadColor, PayloadLayout, Preset,
    Samples,
};

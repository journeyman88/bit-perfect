// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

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
//! Each format is a feature of the crate, with a module of the same name:
//!
//! | Feature | Encoder | Enabled by default |
//! |---|---|---|
//! | `jpeg2000` | `jpeg2000::Jpeg2000Encoder` | yes |
//! | `png` | `png::PngEncoder` | yes |
//! | `qoi` | `qoi::QoiEncoder` | yes |
//! | `webp` | `webp::WebpEncoder` | yes |
#![cfg_attr(
    feature = "png",
    doc = r#"
A PNG file at the highest effort:

```
use bit_perfect::png::PngEncoder;
use bit_perfect::{
    ChannelLayout, Effort, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples,
};

let rgb = [255, 0, 0, 0, 255, 0];
let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U8(&rgb))?;
let options = EncodeOptions::default().with_effort(Effort::MAX);
let file = PngEncoder::new().encode(image, &Metadata::default(), &options)?;
# assert!(file.starts_with(b"\x89PNG"));
# Ok::<(), Box<dyn std::error::Error>>(())
```
"#
)]
#![cfg_attr(
    feature = "qoi",
    doc = r#"
A QOI file, the fastest to write and to read:

```
use bit_perfect::qoi::QoiEncoder;
use bit_perfect::{ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples};

let rgb = [255, 0, 0, 0, 255, 0];
let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U8(&rgb))?;
let file = QoiEncoder::new().encode(image, &Metadata::default(), &EncodeOptions::default())?;
# assert!(file.starts_with(b"qoif"));
# Ok::<(), Box<dyn std::error::Error>>(())
```
"#
)]
#![cfg_attr(
    feature = "webp",
    doc = r#"
A lossless WebP file, with the settings for photographs:

```
use bit_perfect::webp::WebpEncoder;
use bit_perfect::{
    ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Preset, Samples,
};

let rgb = [255, 0, 0, 0, 255, 0];
let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U8(&rgb))?;
let options = EncodeOptions::default().with_preset(Preset::Photo);
let file = WebpEncoder::new().encode(image, &Metadata::default(), &options)?;
# assert!(file.starts_with(b"RIFF"));
# Ok::<(), Box<dyn std::error::Error>>(())
```
"#
)]
#![cfg_attr(
    feature = "jpeg2000",
    doc = r#"
A JPEG 2000 file, with 16 bits per sample:

```
use bit_perfect::jpeg2000::Jpeg2000Encoder;
use bit_perfect::{
    ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples,
};

let gray = [0, 1000, 40000, 65535];
let image = ImageView::new(2, 2, ChannelLayout::Gray, Samples::U16(&gray))?;
let options = EncodeOptions::default();
let file = Jpeg2000Encoder::new().encode(image, &Metadata::default(), &options)?;
# assert_eq!(&file[4..8], b"jP  ");
# Ok::<(), Box<dyn std::error::Error>>(())
```
"#
)]

pub use bit_perfect_core::{
    ChannelLayout, Effort, EncodeError, EncodeOptions, EncodedPayload, FormatInfo, ImageEncoder,
    ImageView, InputError, Metadata, MetadataKind, Palette, PayloadColor, PayloadLayout, Preset,
    Samples,
};

#[cfg(feature = "jpeg2000")]
pub use bit_perfect_jpeg2000 as jpeg2000;
#[cfg(feature = "png")]
pub use bit_perfect_png as png;
#[cfg(feature = "qoi")]
pub use bit_perfect_qoi as qoi;
#[cfg(feature = "webp")]
pub use bit_perfect_webp as webp;

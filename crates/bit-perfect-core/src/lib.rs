// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Common types and shared primitives of the bit-perfect image encoders.
//!
//! Most users need only the `bit-perfect` crate, which re-exports the public
//! interface defined here.

#[doc(hidden)]
pub mod deflate;
mod encoder;
mod error;
mod image;
mod metadata;
mod options;
mod palette;
#[doc(hidden)]
pub mod primitives;

pub use encoder::{EncodedPayload, FormatInfo, ImageEncoder, PayloadColor, PayloadLayout};
pub use error::{EncodeError, InputError};
pub use image::{ChannelLayout, ImageView, Samples};
pub use metadata::{Metadata, MetadataKind};
pub use options::{Effort, EncodeOptions, Preset};
pub use palette::Palette;

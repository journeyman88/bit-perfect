// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! PNG encoder whose output is identical on every machine.
//!
//! [`PngEncoder`] implements the interface common to every format,
//! [`ImageEncoder`](bit_perfect_core::ImageEncoder), and has the settings that
//! only PNG has. Most users need only the `bit-perfect` crate, which exports
//! this one as `bit_perfect::png`.

#![forbid(unsafe_code)]

mod analysis;
mod chunk;
mod color;
mod encoder;
mod filter;
mod form;
mod level;
mod metadata;
mod pixel;
mod search;
mod settings;

pub use color::PngColor;
pub use encoder::PngEncoder;
pub use settings::{ColorSpace, InvalidDensity, PixelDensity, RenderingIntent};

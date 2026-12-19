// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Lossless WebP encoder whose output is identical on every machine.
//!
//! [`WebpEncoder`] implements the interface common to every format,
//! [`ImageEncoder`](bit_perfect_core::ImageEncoder), and has the settings that
//! only WebP has. Most users need only the `bit-perfect` crate, which exports
//! this one as `bit_perfect::webp`.

#![forbid(unsafe_code)]

mod cache;
mod cluster;
mod code;
mod container;
mod encoder;
mod histogram;
mod image;
mod level;
mod matcher;
mod metadata;
mod nearby;
mod palette;
mod parse;
mod predictor;
mod search;
mod shift;
mod source;
#[cfg(test)]
mod testing;
mod token;
mod transform;

pub use encoder::WebpEncoder;

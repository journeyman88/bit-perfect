// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Lossless JPEG 2000 encoder whose output is identical on every machine.
//!
//! [`Jpeg2000Encoder`] implements the interface common to every format,
//! [`ImageEncoder`](bit_perfect_core::ImageEncoder), and has the settings that
//! only JPEG 2000 has. Most users need only the `bit-perfect` crate, which
//! exports this one as `bit_perfect::jpeg2000`.

#![forbid(unsafe_code)]

mod coder;
mod codestream;
mod container;
mod encoder;
mod level;
mod metadata;
mod mq;
mod packet;
mod search;
mod source;
mod tile;
mod wavelet;

pub use encoder::Jpeg2000Encoder;

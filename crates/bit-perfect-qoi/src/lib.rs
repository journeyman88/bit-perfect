// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! QOI encoder whose output is identical on every machine.
//!
//! [`QoiEncoder`] implements the interface common to every format,
//! [`ImageEncoder`](bit_perfect_core::ImageEncoder), and has the settings that
//! only QOI has. Most users need only the `bit-perfect` crate, which exports
//! this one as `bit_perfect::qoi`.

#![forbid(unsafe_code)]

mod chunks;
mod encoder;

pub use encoder::{ColorSpace, QoiEncoder};

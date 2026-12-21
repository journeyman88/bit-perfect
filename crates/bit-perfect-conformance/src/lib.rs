// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Checks and test tools for the bit-perfect crates. Never published.
//!
//! - [`kit`]: the checks every encoder must pass, on the images of
//!   [`images`] and with the hashes of [`golden`];
//! - [`bytes`] and [`inflate`]: data and decoders to test compressors;
//! - [`compare`]: what the examples that compare encoders share;
//! - [`libpng`]: the reference implementation of PNG, to check and compare;
//! - [`libwebp`]: the reference implementation of WebP;
//! - [`vp8l`]: a simple decoder of lossless WebP that tells how an image is
//!   stored;
//! - [`openjpeg`]: a reference implementation of JPEG 2000;
//! - [`jpeg2000`]: an independent decoder of JPEG 2000;
//! - [`j2k`]: a simple and strict decoder of JPEG 2000 that tells how an image
//!   is stored;
//! - [`qoi`]: the reference implementation of QOI;
//! - [`qoi_chunks`]: a strict reader of QOI files that lists their chunks;
//! - [`float_scan`]: finds floating point in the sources.

pub mod bytes;
pub mod compare;
pub mod float_scan;
pub mod golden;
pub mod images;
pub mod inflate;
pub mod j2k;
pub mod jpeg2000;
pub mod kit;
pub mod libpng;
pub mod libwebp;
pub mod openjpeg;
pub mod qoi;
pub mod qoi_chunks;
pub mod vp8l;
pub mod workspace;

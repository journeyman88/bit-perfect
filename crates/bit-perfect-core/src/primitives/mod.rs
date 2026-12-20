// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Building blocks that are not tied to one image format.
//!
//! Not part of the public API: they may change in any release. The codecs can
//! rely on them because the crates require each other at the same version.

pub mod bits;
pub mod colors;
pub mod cost;
pub mod huffman;
pub mod metadata;
pub mod order;
pub mod parallel;
pub mod pixels;

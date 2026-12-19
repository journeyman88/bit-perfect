// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! DEFLATE (RFC 1951) and zlib (RFC 1950) compressor whose output is identical
//! on every machine: it depends only on the version of the library, the data
//! and the effort.
//!
//! For the encoders of this project: not part of the public API, it may change
//! in any release.
//!
//! ```
//! use bit_perfect_core::Effort;
//! use bit_perfect_core::deflate::{DeflateOptions, zlib};
//!
//! let options = DeflateOptions::default().with_effort(Effort::MAX);
//! let compressed = zlib(b"tick tock tick tock tick tock", &options);
//! assert!(compressed.len() < 29);
//! ```

#![forbid(unsafe_code)]

mod adler;
mod block;
mod level;
mod matcher;
mod optimal;
mod parse;
mod running;
mod segment;
mod split;
mod symbols;

use crate::Effort;

/// How to compress.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DeflateOptions {
    /// Default: 5.
    pub effort: Effort,
    /// Use only the calling thread. It never changes the output, only the
    /// speed. Default: false, which uses the current `rayon` pool.
    pub single_thread: bool,
}

impl DeflateOptions {
    #[must_use]
    pub const fn with_effort(mut self, effort: Effort) -> Self {
        self.effort = effort;
        self
    }

    #[must_use]
    pub const fn with_single_thread(mut self, single_thread: bool) -> Self {
        self.single_thread = single_thread;
        self
    }
}

/// Compresses `data` to a raw DEFLATE stream.
#[must_use]
pub fn deflate(data: &[u8], options: &DeflateOptions) -> Vec<u8> {
    segment::compress(Vec::new(), data, options)
}

/// Compresses `data` to a zlib stream.
///
/// The header is always the same: decoders ignore the level it declares.
#[must_use]
pub fn zlib(data: &[u8], options: &DeflateOptions) -> Vec<u8> {
    let mut stream = segment::compress(vec![0x78, 0x9c], data, options);
    stream.extend(adler::adler32(data).to_be_bytes());
    stream
}

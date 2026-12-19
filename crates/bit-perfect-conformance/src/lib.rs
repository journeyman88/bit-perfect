// SPDX-License-Identifier: Apache-2.0

//! Checks and test tools for the bit-perfect crates. Never published.
//!
//! - [`kit`]: the checks every encoder must pass, on the images of
//!   [`images`] and with the hashes of [`golden`];
//! - [`bytes`] and [`inflate`]: data and decoders to test compressors;
//! - [`float_scan`]: finds floating point in the sources.

pub mod bytes;
pub mod float_scan;
pub mod golden;
pub mod images;
pub mod inflate;
pub mod kit;
pub mod workspace;

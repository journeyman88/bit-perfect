// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and time with libwebp and with our PNG encoder:
//!
//! ```sh
//! cargo run --release -p bit-perfect-webp --example compare_webp -- [OPTIONS] [PNG...]
//! ```
//!
//! The options are those of `bit_perfect_conformance::compare`: `-o` leaves out
//! the other encoders, which are slow. The images that need 16 bits are left
//! out, because WebP cannot store them.

use bit_perfect_conformance::compare::{Arguments, Encoders, Result};
use bit_perfect_conformance::{libpng, libwebp};
use bit_perfect_core::{Effort, EncodeOptions};
use bit_perfect_png::PngEncoder;
use bit_perfect_webp::WebpEncoder;

fn main() -> Result<()> {
    let mut arguments = Arguments::read(1)?;
    arguments.only_8_bits();
    let mut encoders = Encoders::default();
    if arguments.others {
        for level in [0, 1, 3, 6, 9] {
            encoders.add(
                format!("libwebp 1.6, lossless level {level}"),
                |image| Ok(libwebp::Prepared::new(image)?),
                move |image| Ok(image.encode(level)?),
            );
        }
    }
    if arguments.other_formats {
        for level in [5, 9] {
            let options = EncodeOptions::default().with_effort(Effort::new(level)?);
            let name = format!("bit-perfect PNG, effort {level}");
            encoders.add_ours(name, PngEncoder::new(), options, libpng::decode);
        }
    }
    encoders.add_efforts(&arguments, WebpEncoder::new, libwebp::decode);
    encoders.run(&arguments, "WebP")
}

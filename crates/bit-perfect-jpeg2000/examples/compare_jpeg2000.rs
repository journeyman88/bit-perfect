// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and time with OpenJPEG and with our other encoders:
//!
//! ```sh
//! cargo run --release -p bit-perfect-jpeg2000 --example compare_jpeg2000 -- [OPTIONS] [PNG...]
//! ```
//!
//! The options are those of `bit_perfect_conformance::compare`: `-o` leaves out
//! the other encoders. WebP cannot store the images that need 16 bits, so it is
//! compared only if there are none.

use bit_perfect_conformance::compare::{Arguments, Encoders, Result};
use bit_perfect_conformance::openjpeg::{self, Prepared, Settings};
use bit_perfect_conformance::{libpng, libwebp};
use bit_perfect_core::{Effort, EncodeOptions};
use bit_perfect_jpeg2000::Jpeg2000Encoder;
use bit_perfect_png::PngEncoder;
use bit_perfect_webp::WebpEncoder;

/// The smallest file of OpenJPEG with several levels, and with and without the
/// color transform.
fn best_of_openjpeg(image: &Prepared) -> Result<Vec<u8>> {
    let mut best: Option<Vec<u8>> = None;
    for levels in [5, 2, 1, 0] {
        for color_transform in [true, false] {
            let settings = Settings {
                levels,
                color_transform,
                ..Settings::default()
            };
            let file = image.encode(&settings)?;
            if best.as_ref().is_none_or(|best| file.len() < best.len()) {
                best = Some(file);
            }
        }
    }
    Ok(best.ok_or("no settings")?)
}

fn main() -> Result<()> {
    let arguments = Arguments::read(1)?;
    let mut encoders = Encoders::default();
    if arguments.others {
        let default = Settings::default();
        let bypass = Settings {
            bypass: true,
            ..default
        };
        for (name, settings) in [("defaults", default), ("bypass", bypass)] {
            encoders.add(
                format!("OpenJPEG 2.5, {name}"),
                |image| Ok(Prepared::new(image)),
                move |image| Ok(image.encode(&settings)?),
            );
        }
        encoders.add(
            "OpenJPEG 2.5, best of 8 settings",
            |image| Ok(Prepared::new(image)),
            best_of_openjpeg,
        );
    }
    if arguments.other_formats {
        let all_8_bits = arguments.samples.iter().all(|(_, i)| i.fits_8_bits());
        for level in [5, 9] {
            let options = EncodeOptions::default().with_effort(Effort::new(level)?);
            let name = format!("bit-perfect PNG, effort {level}");
            encoders.add_ours(name, PngEncoder::new(), options.clone(), libpng::decode);
            if all_8_bits {
                let name = format!("bit-perfect WebP, effort {level}");
                encoders.add_ours(name, WebpEncoder::new(), options, libwebp::decode);
            }
        }
    }
    encoders.add_efforts(&arguments, Jpeg2000Encoder::new, openjpeg::decode);
    encoders.run(&arguments, "JPEG 2000")
}

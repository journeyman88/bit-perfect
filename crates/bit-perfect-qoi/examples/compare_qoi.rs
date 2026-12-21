// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and speed with the reference implementation, with the `qoi`
//! crate and with the other encoders at effort 0:
//!
//! ```sh
//! cargo run --release -p bit-perfect-qoi --example compare_qoi -- [OPTIONS] [PNG...]
//! ```
//!
//! The options are those of `bit_perfect_conformance::compare`, but efforts and
//! presets change nothing. The images that need 16 bits are left out, because
//! QOI cannot store them. Each image is encoded five times unless `-r` tells
//! otherwise.

use bit_perfect_conformance::compare::{Arguments, Encoders, Result};
use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::{libpng, libwebp, qoi as reference};
use bit_perfect_core::{Effort, EncodeOptions};
use bit_perfect_png::PngEncoder;
use bit_perfect_qoi::QoiEncoder;
use bit_perfect_webp::WebpEncoder;

fn main() -> Result<()> {
    let mut arguments = Arguments::read(5)?;
    arguments.only_8_bits();
    // The other QOI encoders accept only RGB and RGBA, so everybody gets them.
    for (_, image) in &mut arguments.samples {
        *image = reference::prepare(image).ok_or("only images of 8 bits are left")?;
    }
    let mut encoders = Encoders::default();
    let options = EncodeOptions::default();
    encoders.add_ours("bit-perfect", QoiEncoder::new(), options, reference::decode);
    if arguments.others {
        // The images have the right form already: the copy is not timed.
        let copy = |image: &Image| Ok(image.clone());
        encoders.add("qoi.h", copy, |image| Ok(reference::encode(image)?));
        encoders.add("qoi 0.4.1", copy, |image| {
            let SampleBuf::U8(samples) = &image.samples else {
                return Err("8 bits".into());
            };
            Ok(qoi::encode_to_vec(samples, image.width, image.height)?)
        });
    }
    if arguments.other_formats {
        let fast = EncodeOptions::default().with_effort(Effort::MIN);
        let name = "bit-perfect PNG, effort 0";
        encoders.add_ours(name, PngEncoder::new(), fast.clone(), libpng::decode);
        let name = "bit-perfect WebP, effort 0";
        encoders.add_ours(name, WebpEncoder::new(), fast, libwebp::decode);
    }
    encoders.run(&arguments, "QOI")
}

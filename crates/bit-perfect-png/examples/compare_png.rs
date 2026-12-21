// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and time with libpng, the `png` crate and oxipng:
//!
//! ```sh
//! cargo run --release -p bit-perfect-png --example compare_png -- [OPTIONS] [PNG...]
//! ```
//!
//! The options are those of `bit_perfect_conformance::compare`: `-o` leaves out
//! the other encoders, which are slow.

use bit_perfect_conformance::compare::{Arguments, Encoders, Result};
use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::libpng;
use bit_perfect_core::ChannelLayout;
use bit_perfect_png::PngEncoder;

/// The pixels as the `png` crate takes them.
struct Raw {
    width: u32,
    height: u32,
    color: png::ColorType,
    depth: png::BitDepth,
    data: Vec<u8>,
}

fn raw(image: &Image) -> Raw {
    let (depth, data) = match &image.samples {
        SampleBuf::U8(samples) => (png::BitDepth::Eight, samples.clone()),
        SampleBuf::U16(samples) => {
            let bytes = samples.iter().flat_map(|v| v.to_be_bytes()).collect();
            (png::BitDepth::Sixteen, bytes)
        }
    };
    Raw {
        width: image.width,
        height: image.height,
        color: match image.layout {
            ChannelLayout::Gray => png::ColorType::Grayscale,
            ChannelLayout::GrayAlpha => png::ColorType::GrayscaleAlpha,
            ChannelLayout::Rgb => png::ColorType::Rgb,
            ChannelLayout::Rgba => png::ColorType::Rgba,
        },
        depth,
        data,
    }
}

fn png_crate(raw: &Raw, compression: png::DeflateCompression) -> Result<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, raw.width, raw.height);
    encoder.set_color(raw.color);
    encoder.set_depth(raw.depth);
    encoder.set_deflate_compression(compression);
    encoder.set_filter(png::Filter::Adaptive);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&raw.data)?;
    writer.finish()?;
    Ok(file)
}

/// oxipng takes a PNG file: this one is not compressed.
fn uncompressed(image: &Image) -> Result<Vec<u8>> {
    png_crate(&raw(image), png::DeflateCompression::NoCompression)
}

fn oxipng(file: &[u8], level: u8) -> Result<Vec<u8>> {
    let mut options = oxipng::Options::from_preset(level);
    options.force = true;
    Ok(oxipng::optimize_from_memory(file, &options)?)
}

fn main() -> Result<()> {
    let arguments = Arguments::read(1)?;
    let mut encoders = Encoders::default();
    if arguments.others {
        for level in [1, 6, 9] {
            encoders.add(
                format!("libpng 1.6.50, level {level}"),
                |image| Ok(libpng::Prepared::new(image)),
                move |image| Ok(image.encode(level)?),
            );
        }
        for (name, compression) in [
            ("fastest", png::DeflateCompression::FdeflateUltraFast),
            ("level 9", png::DeflateCompression::Level(9)),
        ] {
            encoders.add(
                format!("png 0.18, {name}, adaptive filters"),
                |image| Ok(raw(image)),
                move |raw| png_crate(raw, compression),
            );
        }
        for level in [2, 4, 6] {
            let name = format!("oxipng 10.2, level {level}");
            encoders.add(name, uncompressed, move |file| oxipng(file, level));
        }
    }
    encoders.add_efforts(&arguments, PngEncoder::new, libpng::decode);
    encoders.run(&arguments, "PNG")
}

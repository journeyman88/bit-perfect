// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and time with libpng, the `png` crate and oxipng:
//!
//! ```sh
//! cargo run --release -p bit-perfect-png --example compare_png -- [-o] [-p PRESET] [-e EFFORTS] [PNG...]
//! ```
//!
//! `-o` leaves out the other encoders, which are slow. The arguments are PNG
//! files or directories that contain them. Without any, it uses the benchmark images of the repository. Each column adds up the
//! images of one kind: the part of their name before the first `-`.

#![allow(
    clippy::default_numeric_fallback,
    clippy::disallowed_types,
    clippy::float_arithmetic
)]

use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Instant;

use bit_perfect_conformance::images::{self, Image, SampleBuf};
use bit_perfect_conformance::libpng;
use bit_perfect_core::{ChannelLayout, Effort, EncodeOptions, ImageEncoder, Metadata, Preset};
use bit_perfect_png::PngEncoder;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Encode = Box<dyn Fn(&Image) -> Result<Vec<u8>>>;

fn read(path: &Path) -> Result<Image> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(std::fs::read(path)?));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut data)?;
    data.truncate(info.buffer_size());
    let layout = match info.color_type {
        png::ColorType::Grayscale => ChannelLayout::Gray,
        png::ColorType::GrayscaleAlpha => ChannelLayout::GrayAlpha,
        png::ColorType::Rgb => ChannelLayout::Rgb,
        png::ColorType::Rgba => ChannelLayout::Rgba,
        png::ColorType::Indexed => return Err("the palette was not expanded".into()),
    };
    let samples = if info.bit_depth == png::BitDepth::Sixteen {
        let (pairs, _) = data.as_chunks();
        SampleBuf::U16(pairs.iter().map(|&pair| u16::from_be_bytes(pair)).collect())
    } else {
        SampleBuf::U8(data)
    };
    Ok(Image {
        width: info.width,
        height: info.height,
        layout,
        samples,
    })
}

/// The pixels as the `png` crate and oxipng take them.
fn raw(image: &Image) -> (png::ColorType, png::BitDepth, Vec<u8>) {
    let color = match image.layout {
        ChannelLayout::Gray => png::ColorType::Grayscale,
        ChannelLayout::GrayAlpha => png::ColorType::GrayscaleAlpha,
        ChannelLayout::Rgb => png::ColorType::Rgb,
        ChannelLayout::Rgba => png::ColorType::Rgba,
    };
    match &image.samples {
        SampleBuf::U8(samples) => (color, png::BitDepth::Eight, samples.clone()),
        SampleBuf::U16(samples) => {
            let bytes = samples.iter().flat_map(|v| v.to_be_bytes()).collect();
            (color, png::BitDepth::Sixteen, bytes)
        }
    }
}

fn png_crate(image: &Image, compression: png::DeflateCompression) -> Result<Vec<u8>> {
    let (color, depth, data) = raw(image);
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, image.width, image.height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    encoder.set_deflate_compression(compression);
    encoder.set_filter(png::Filter::Adaptive);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&data)?;
    writer.finish()?;
    Ok(file)
}

fn oxipng(image: &Image, level: u8) -> Result<Vec<u8>> {
    let file = png_crate(image, png::DeflateCompression::NoCompression)?;
    let mut options = oxipng::Options::from_preset(level);
    options.force = true;
    Ok(oxipng::optimize_from_memory(&file, &options)?)
}

fn files(path: &Path) -> Result<Vec<PathBuf>> {
    if !path.is_dir() {
        return Ok(vec![path.to_path_buf()]);
    }
    let mut files = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "png") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn main() -> Result<()> {
    let mut others = true;
    let mut preset = Preset::Generic;
    let mut efforts = String::from("0123456789");
    let mut samples: Vec<(String, Image)> = Vec::new();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "-o" => others = false,
            "-p" => {
                preset = match arguments.next().as_deref() {
                    Some("generic") => Preset::Generic,
                    Some("photo") => Preset::Photo,
                    Some("picture") => Preset::Picture,
                    Some("graphics") => Preset::Graphics,
                    _ => return Err("-p needs generic, photo, picture or graphics".into()),
                }
            }
            "-e" => efforts = arguments.next().ok_or("-e needs digits, such as 159")?,
            path => {
                for file in files(Path::new(path))? {
                    let name = file.file_stem().unwrap_or_default().to_string_lossy();
                    samples.push((name.into_owned(), read(&file)?));
                }
            }
        }
    }
    if samples.is_empty() {
        samples = images::benchmark()
            .into_iter()
            .map(|(name, image)| (name.to_owned(), image))
            .collect();
    }

    let mut encoders: Vec<(String, Encode)> = Vec::new();
    if others {
        for level in [1, 6, 9] {
            let encode = move |image: &Image| Ok(libpng::encode(image, level)?);
            encoders.push((format!("libpng {level}"), Box::new(encode)));
        }
        for (name, compression) in [
            ("png fastest", png::DeflateCompression::FdeflateUltraFast),
            ("png 9", png::DeflateCompression::Level(9)),
        ] {
            let encode = move |image: &Image| png_crate(image, compression);
            encoders.push((name.into(), Box::new(encode)));
        }
        for level in [2, 4, 6] {
            let encode = move |image: &Image| oxipng(image, level);
            encoders.push((format!("oxipng {level}"), Box::new(encode)));
        }
    }
    for digit in efforts.bytes() {
        let level = digit.wrapping_sub(b'0');
        let options = EncodeOptions::default()
            .with_effort(Effort::new(level)?)
            .with_preset(preset);
        encoders.push((
            format!("effort {level}"),
            Box::new(move |image| {
                Ok(PngEncoder::new().encode(image.view(), &Metadata::default(), &options)?)
            }),
        ));
    }

    let kind = |name: &str| name.split('-').next().unwrap_or_default().to_owned();
    let kinds: BTreeMap<String, usize> = samples.iter().map(|(name, _)| (kind(name), 0)).collect();
    print!("{:12}", "");
    for kind in kinds.keys() {
        print!("{kind:>11}");
    }
    println!("{:>12}{:>9}", "total", "seconds");
    for (name, encode) in &encoders {
        let mut totals = kinds.clone();
        let start = Instant::now();
        for (sample, image) in &samples {
            *totals.entry(kind(sample)).or_default() += encode(image)?.len();
        }
        let seconds = start.elapsed().as_secs_f64();
        print!("{name:12}");
        for total in totals.values() {
            print!("{total:>11}");
        }
        println!("{:>12}{seconds:>9.2}", totals.values().sum::<usize>());
    }
    Ok(())
}

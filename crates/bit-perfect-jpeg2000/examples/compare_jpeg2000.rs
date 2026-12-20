// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and time with OpenJPEG and with our other encoders:
//!
//! ```sh
//! cargo run --release -p bit-perfect-jpeg2000 --example compare_jpeg2000 -- [-o] [-v] [-p PRESET] [-e EFFORTS] [PNG...]
//! ```
//!
//! `-o` leaves out the other encoders. `-v` decodes every file with OpenJPEG,
//! outside the time measured, and checks it. The arguments are PNG files or
//! directories that contain them. Without any, it uses the benchmark images of
//! the repository. Each column adds up the images of one kind: the part of
//! their name before the first `-`. WebP cannot store the images that need 16
//! bits, so it is compared only if there are none.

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
use bit_perfect_conformance::openjpeg::{self, Settings};
use bit_perfect_core::{ChannelLayout, Effort, EncodeOptions, ImageEncoder, Metadata, Preset};
use bit_perfect_jpeg2000::Jpeg2000Encoder;
use bit_perfect_png::PngEncoder;
use bit_perfect_webp::WebpEncoder;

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

/// The smallest file of OpenJPEG with several levels, and with and without the
/// color transform.
fn best_of_openjpeg(image: &Image) -> Result<Vec<u8>> {
    let mut best: Option<Vec<u8>> = None;
    for levels in [5, 2, 1, 0] {
        for color_transform in [true, false] {
            let settings = Settings {
                levels,
                color_transform,
                ..Settings::default()
            };
            let file = openjpeg::encode(image, &settings)?;
            if best.as_ref().is_none_or(|best| file.len() < best.len()) {
                best = Some(file);
            }
        }
    }
    Ok(best.ok_or("no settings")?)
}

fn main() -> Result<()> {
    let mut others = true;
    let mut verify = false;
    let mut preset = Preset::Generic;
    let mut efforts = String::from("0123456789");
    let mut samples: Vec<(String, Image)> = Vec::new();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "-o" => others = false,
            "-v" => verify = true,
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
        let default = Settings::default();
        let bypass = Settings {
            bypass: true,
            ..default
        };
        for (name, settings) in [("OpenJPEG", default), ("bypass", bypass)] {
            let encode = move |image: &Image| Ok(openjpeg::encode(image, &settings)?);
            encoders.push((name.to_owned(), Box::new(encode)));
        }
        encoders.push(("best of 8".to_owned(), Box::new(best_of_openjpeg)));
        let mut add = |name: &str, encoder: fn() -> Box<dyn ImageEncoder>| -> Result<()> {
            for level in [5, 9] {
                let options = EncodeOptions::default().with_effort(Effort::new(level)?);
                let encode = move |image: &Image| {
                    Ok(encoder().encode(image.view(), &Metadata::default(), &options)?)
                };
                encoders.push((format!("{name} {level}"), Box::new(encode)));
            }
            Ok(())
        };
        add("PNG", || Box::new(PngEncoder::new()))?;
        if samples.iter().all(|(_, image)| image.fits_8_bits()) {
            add("WebP", || Box::new(WebpEncoder::new()))?;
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
                Ok(Jpeg2000Encoder::new().encode(image.view(), &Metadata::default(), &options)?)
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
        let mut seconds = 0.0;
        for (sample, image) in &samples {
            let start = Instant::now();
            let file = encode(image)?;
            seconds += start.elapsed().as_secs_f64();
            *totals.entry(kind(sample)).or_default() += file.len();
            if verify && file.starts_with(b"\0\0\0\x0cjP") {
                let decoded = openjpeg::decode(&file).map_err(|e| format!("{sample}: {e}"))?;
                if decoded.rgba16() != image.rgba16() {
                    return Err(format!("{name}: {sample} is not lossless").into());
                }
            }
        }
        print!("{name:12}");
        for total in totals.values() {
            print!("{total:>11}");
        }
        println!("{:>12}{seconds:>9.2}", totals.values().sum::<usize>());
    }
    Ok(())
}

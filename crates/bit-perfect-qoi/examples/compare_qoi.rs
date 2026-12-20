// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and speed with the reference implementation, with the `qoi`
//! crate and with the other encoders at effort 0:
//!
//! ```sh
//! cargo run --release -p bit-perfect-qoi --example compare_qoi -- [-o] [PNG...]
//! ```
//!
//! `-o` leaves out the other encoders. The arguments are PNG files or
//! directories that contain them; without any, it uses the benchmark images of
//! the repository. The images that need 16 bits are left out, because QOI
//! cannot store them. Each image is encoded several times, and the shortest
//! time counts. The speed is in millions of pixels per second.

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
use bit_perfect_conformance::qoi as reference;
use bit_perfect_core::{ChannelLayout, Effort, EncodeOptions, ImageEncoder, Metadata};
use bit_perfect_png::PngEncoder;
use bit_perfect_qoi::QoiEncoder;
use bit_perfect_webp::WebpEncoder;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Encode = Box<dyn Fn(&Image) -> Result<Vec<u8>>>;

const ROUNDS: u32 = 5;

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

fn with(encoder: impl ImageEncoder + 'static, options: EncodeOptions) -> Encode {
    Box::new(move |image| Ok(encoder.encode(image.view(), &Metadata::default(), &options)?))
}

fn main() -> Result<()> {
    let mut others = true;
    let mut samples: Vec<(String, Image)> = Vec::new();
    for argument in std::env::args().skip(1) {
        if argument == "-o" {
            others = false;
            continue;
        }
        for file in files(Path::new(&argument))? {
            let name = file.file_stem().unwrap_or_default().to_string_lossy();
            samples.push((name.into_owned(), read(&file)?));
        }
    }
    if samples.is_empty() {
        samples = images::benchmark()
            .into_iter()
            .map(|(name, image)| (name.to_owned(), image))
            .collect();
    }
    let before = samples.len();
    // The other QOI encoders accept only RGB and RGBA, so everybody gets them.
    let samples: Vec<(String, Image)> = samples
        .iter()
        .filter_map(|(name, image)| Some((name.clone(), reference::prepare(image)?)))
        .collect();
    if samples.len() < before {
        println!("{} images need 16 bits: left out", before - samples.len());
    }

    let single = EncodeOptions::default().with_single_thread(true);
    let mut encoders: Vec<(&str, Encode)> = vec![
        ("one thread", with(QoiEncoder::new(), single)),
        ("default", with(QoiEncoder::new(), EncodeOptions::default())),
    ];
    if others {
        let fast = EncodeOptions::default().with_effort(Effort::MIN);
        encoders.extend::<[(&str, Encode); 4]>([
            ("qoi.h", Box::new(|image| Ok(reference::encode(image)?))),
            (
                "qoi crate",
                Box::new(|image| {
                    let SampleBuf::U8(samples) = &image.samples else {
                        return Err("8 bits".into());
                    };
                    Ok(qoi::encode_to_vec(samples, image.width, image.height)?)
                }),
            ),
            ("PNG 0", with(PngEncoder::new(), fast.clone())),
            ("WebP 0", with(WebpEncoder::new(), fast)),
        ]);
    }

    let kind = |name: &str| name.split('-').next().unwrap_or_default().to_owned();
    let kinds: BTreeMap<String, usize> = samples.iter().map(|(name, _)| (kind(name), 0)).collect();
    print!("{:12}", "");
    for kind in kinds.keys() {
        print!("{kind:>11}");
    }
    println!("{:>12}{:>9}", "total", "Mpx/s");
    let pixels: u64 = samples
        .iter()
        .map(|(_, image)| u64::from(image.width) * u64::from(image.height))
        .sum();
    for (name, encode) in &encoders {
        let mut totals = kinds.clone();
        let mut seconds = 0.0;
        for (sample, image) in &samples {
            let mut shortest = f64::INFINITY;
            let mut size = 0;
            for _ in 0..ROUNDS {
                let start = Instant::now();
                let file = encode(image)?;
                shortest = shortest.min(start.elapsed().as_secs_f64());
                size = file.len();
            }
            seconds += shortest;
            *totals.entry(kind(sample)).or_default() += size;
        }
        print!("{name:12}");
        for total in totals.values() {
            print!("{total:>11}");
        }
        let speed = pixels as f64 / 1e6 / seconds;
        println!("{:>12}{speed:>9.0}", totals.values().sum::<usize>());
    }
    Ok(())
}

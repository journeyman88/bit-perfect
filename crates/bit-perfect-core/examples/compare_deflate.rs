// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compares size and speed with zlib and libdeflate on the benchmark data:
//! `cargo run --release -p bit-perfect-core --example compare_deflate`.
//!
//! An argument limits the rows to the names that contain it.

#![allow(
    clippy::default_numeric_fallback,
    clippy::disallowed_types,
    clippy::float_arithmetic
)]

use std::io::Write;
use std::time::Instant;

use bit_perfect_conformance::bytes;
use bit_perfect_core::Effort;
use bit_perfect_core::deflate::{DeflateOptions, deflate};

type Compress = Box<dyn Fn(&[u8]) -> usize>;

fn zlib(level: u32) -> Compress {
    Box::new(move |data| {
        let level = flate2::Compression::new(level);
        let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), level);
        encoder.write_all(data).expect("writes to memory");
        encoder.finish().expect("writes to memory").len()
    })
}

fn libdeflate(level: i32) -> Compress {
    Box::new(move |data| {
        let level = libdeflater::CompressionLvl::new(level).expect("valid level");
        let mut compressor = libdeflater::Compressor::new(level);
        let mut output = vec![0; compressor.deflate_compress_bound(data.len())];
        compressor
            .deflate_compress(data, &mut output)
            .expect("the buffer is large enough")
    })
}

fn ours(effort: u8) -> Compress {
    let options = DeflateOptions::default()
        .with_effort(Effort::new(effort).expect("valid effort"))
        .with_single_thread(true);
    Box::new(move |data| deflate(data, &options).len())
}

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default();
    let mut compressors: Vec<(String, Compress)> = Vec::new();
    for level in [1, 6, 9] {
        compressors.push((format!("zlib {level}"), zlib(level)));
    }
    for level in [1, 6, 9, 12] {
        compressors.push((format!("libdeflate {level}"), libdeflate(level)));
    }
    for effort in 0..=9 {
        compressors.push((format!("effort {effort}"), ours(effort)));
    }
    let samples = bytes::benchmark();
    print!("{:14}", "");
    for sample in &samples {
        let name = sample.name.replace("-smooth-300x200", "");
        print!("{:>15}", name.get(..14).unwrap_or(&name));
    }
    println!("{:>10}{:>9}", "total", "MB/s");
    for (name, compress) in &compressors {
        if !name.contains(&filter) {
            continue;
        }
        let start = Instant::now();
        let sizes: Vec<usize> = samples.iter().map(|s| compress(&s.data)).collect();
        let seconds = start.elapsed().as_secs_f64();
        print!("{name:14}");
        for size in &sizes {
            print!("{size:>15}");
        }
        let input: usize = samples.iter().map(|s| s.data.len()).sum();
        let speed = input as f64 / 1e6 / seconds;
        println!("{:>10}{speed:>9.1}", sizes.iter().sum::<usize>());
    }
}

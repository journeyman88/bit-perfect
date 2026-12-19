// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The bytes the compressors are tested on, the same on every platform.

use std::collections::BTreeSet;

use crate::images::{self, Random, SampleBuf};

/// A named sequence of bytes.
#[derive(Debug, Clone)]
pub struct Sample {
    /// Unique, and used in the golden files.
    pub name: String,
    pub data: Vec<u8>,
}

fn sample(name: impl Into<String>, data: Vec<u8>) -> Sample {
    Sample {
        name: name.into(),
        data,
    }
}

const SEED: u64 = 0x0123_4567_89ab_cdef;

/// Random bytes.
pub fn random(len: usize) -> Vec<u8> {
    let mut random = Random(SEED);
    (0..len)
        .map(|_| random.next_u16().to_le_bytes()[0])
        .collect()
}

/// Words from a small vocabulary, the first ones much more frequent.
pub fn text(len: usize) -> Vec<u8> {
    let mut random = Random(SEED);
    let words: Vec<Vec<u8>> = (0..600)
        .map(|_| {
            let letters = 1 + random.next_u16() % 9;
            (0..letters)
                .map(|_| {
                    b"etaoinshrdlucmfwypvbgkjqxz"[usize::from(random.next_u16() % 676).isqrt()]
                })
                .collect()
        })
        .collect();
    let mut data = Vec::with_capacity(len + 16);
    while data.len() < len {
        let r = usize::from(random.next_u16());
        data.extend(&words[r * r / 65536 * words.len() / 65536]);
        data.extend(match random.next_u16() % 12 {
            0 => b", ".as_slice(),
            1 => b".\n",
            _ => b" ",
        });
    }
    data.truncate(len);
    data
}

/// `period` random bytes, repeated.
pub fn periodic(len: usize, period: usize) -> Vec<u8> {
    random(period).into_iter().cycle().take(len).collect()
}

/// Data that slows down a search without limits: many positions start like the
/// current one, then differ.
pub fn hostile(len: usize) -> Vec<(&'static str, Vec<u8>)> {
    let mut random = Random(SEED);
    let mut prefixes = Vec::with_capacity(len + 16);
    while prefixes.len() < len {
        prefixes.extend(b"abcdefgh");
        prefixes.extend(random.next_u16().to_le_bytes());
    }
    prefixes.truncate(len);
    // Long runs, each ended by a byte that changes.
    let almost_run = (0..len)
        .map(|i| {
            if i % 257 == 256 {
                random.next_u16().to_le_bytes()[0]
            } else {
                0
            }
        })
        .collect();
    let two_symbols = (0..len)
        .map(|_| u8::from(random.next_u16().is_multiple_of(16)))
        .collect();
    vec![
        ("run", vec![0; len]),
        ("period2", periodic(len, 2)),
        ("period3", periodic(len, 3)),
        ("period300", periodic(len, 300)),
        ("prefixes", prefixes),
        ("almost-run", almost_run),
        ("two-symbols", two_symbols),
    ]
}

/// Like the samples of a photograph: RGB, smooth shapes with some noise.
fn photo(width: i32, height: i32) -> Vec<u8> {
    let mut random = Random(SEED);
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = (x - width / 3, y - height / 2);
            let disc = 160 - (dx * dx + dy * dy) / 400;
            let light = (x + 2 * y) * 90 / (width + 2 * height);
            for channel in 0..3 {
                let noise = i32::from(random.next_u16() % 7) + i32::from(random.next_u16() % 7) - 6;
                let value = disc.max(30 + channel * 12) + light + noise;
                data.push(u8::try_from(value.clamp(0, 255)).expect("clamped"));
            }
        }
    }
    data
}

/// Like a screenshot: RGBA, flat areas with small repeated shapes.
fn screen(width: usize, height: usize) -> Vec<u8> {
    let mut random = Random(SEED);
    let glyphs: Vec<u16> = (0..40 * 8)
        .map(|_| random.next_u16() & random.next_u16())
        .collect();
    let line: Vec<usize> = (0..997)
        .map(|_| usize::from(random.next_u16() % 60))
        .collect();
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let panel = x < width / 5;
            let background = if panel {
                [40, 44, 52, 255]
            } else {
                [250, 250, 250, 255]
            };
            let glyph = line[(x / 10 + y / 14 * 131) % line.len()];
            let (column, row) = (x % 10, y % 14);
            let ink =
                glyph < 40 && column < 8 && row < 8 && glyphs[glyph * 8 + row] >> column & 1 == 1;
            let color: [u8; 4] = match (ink, panel) {
                (false, _) => background,
                (true, true) => [171, 178, 191, 255],
                (true, false) => [20, 20, 20, 255],
            };
            data.extend(color);
        }
    }
    data
}

/// Rows as PNG stores them: a filter byte, then the bytes minus a prediction.
/// `filter` is 0 (none), 1 (left), 2 (above) or 4 (Paeth).
fn png_rows(data: &[u8], stride: usize, bpp: usize, filter: u8) -> Vec<u8> {
    let mut rows = Vec::with_capacity(data.len() + data.len() / stride);
    let at = |y: usize, x: usize| i16::from(data[y * stride + x]);
    for y in 0..data.len() / stride {
        rows.push(filter);
        for x in 0..stride {
            let left = if x >= bpp { at(y, x - bpp) } else { 0 };
            let above = if y > 0 { at(y - 1, x) } else { 0 };
            let corner = if x >= bpp && y > 0 {
                at(y - 1, x - bpp)
            } else {
                0
            };
            let prediction = match filter {
                0 => 0,
                1 => left,
                2 => above,
                _ => {
                    let p = left + above - corner;
                    [left, above, corner]
                        .into_iter()
                        .min_by_key(|v| (p - v).abs())
                        .expect("three items")
                }
            };
            rows.push((at(y, x) - prediction).to_le_bytes()[0]);
        }
    }
    rows
}

/// Realistic data, to compare sizes and times.
pub fn benchmark() -> Vec<Sample> {
    let photo = photo(500, 375);
    let screen = screen(640, 480);
    let mut samples = vec![
        sample("text", text(400_000)),
        sample("photo-paeth", png_rows(&photo, 1500, 3, 4)),
        sample("photo-left", png_rows(&photo, 1500, 3, 1)),
        sample("screen-none", png_rows(&screen, 2560, 4, 0)),
        sample("screen-above", png_rows(&screen, 2560, 4, 2)),
    ];
    for test in images::all() {
        if test.image.width != 300 {
            continue;
        }
        if let SampleBuf::U8(data) = &test.image.samples {
            let rows = png_rows(data, 1200, 4, 1);
            samples.push(sample(format!("{}-left", test.name), rows));
        }
    }
    samples
}

/// Small sequences and limit cases. `segments` are the lengths of the parts
/// into which the compressor splits its input: the data includes lengths
/// around them.
pub fn cases(segments: &[usize]) -> Vec<Sample> {
    let mut samples = vec![
        sample("empty", Vec::new()),
        sample("every-byte", (0..=255).collect()),
        // Matches at the longest distances.
        sample(
            "far-32767",
            [random(300), vec![0; 32_767 - 300], random(300)].concat(),
        ),
        sample(
            "far-32768",
            [random(300), vec![0; 32_768 - 300], random(300)].concat(),
        ),
        sample(
            "far-32769",
            [random(300), vec![0; 32_769 - 300], random(300)].concat(),
        ),
        // Data that changes: one part must be stored, the others compressed.
        sample(
            "mixed",
            [text(50_000), random(90_000), vec![7; 70_000], text(20_000)].concat(),
        ),
    ];
    for len in [1, 2, 3, 4, 5, 8, 100, 257, 258, 259, 260, 1000, 40_000] {
        samples.push(sample(format!("run-{len}"), vec![b'a'; len]));
        samples.push(sample(format!("random-{len}"), random(len)));
        samples.push(sample(format!("text-{len}"), text(len)));
    }
    for len in [65_534, 65_535, 65_536, 131_070, 131_071] {
        samples.push(sample(format!("random-{len}"), random(len)));
    }
    for (name, data) in hostile(70_000) {
        samples.push(sample(format!("hostile-{name}"), data));
    }
    for &segment in segments {
        for len in [segment - 1, segment, segment + 1, 2 * segment + 3] {
            samples.push(sample(format!("random-{len}"), random(len)));
            samples.push(sample(format!("period300-{len}"), periodic(len, 300)));
        }
        samples.push(sample(
            format!("text-{}", segment + 5000),
            text(segment + 5000),
        ));
    }
    // The lengths around the segments may repeat others.
    let mut names = BTreeSet::new();
    samples.retain(|s| names.insert(s.name.clone()));
    samples
}

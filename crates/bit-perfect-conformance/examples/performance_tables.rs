// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Writes the tables of the documents about performance, from what the
//! `compare_*` examples measured with `-t`:
//!
//! ```sh
//! cargo run -p bit-perfect-conformance --example performance_tables -- README.md docs/performance_*.md MEASURES.tsv...
//! ```
//!
//! In each document it replaces what is between `<!-- table NAME -->` and
//! `<!-- end -->`. The names start with a format, such as `PNG`, and then have:
//!
//! - `all`: every real image that the format can store;
//! - `kind KIND`: those of a kind, derived ones too;
//! - `alpha`, `gray`, `few-colors` or `16-bit`: the real images with that
//!   property;
//! - `presets EFFORT`: the sizes and times of each preset at an effort, on each
//!   kind of the real images.
//!
//! `summary` compares the formats. The same encoder must give the same bytes in
//! every measurement, whatever the threads; of the times, the shortest counts.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;

use bit_perfect_conformance::compare::{COLUMNS, Result};

/// The kinds of the images made from others.
const DERIVED: [&str; 4] = ["gray", "palette", "12bit", "12bitlow"];
/// The encoders that can use many threads: the time of the others with many
/// would be the one with one thread again.
const THREADED: [&str; 2] = ["bit-perfect", "oxipng"];
const PRESETS: [&str; 4] = [
    "",
    ", preset Photo",
    ", preset Picture",
    ", preset Graphics",
];

#[derive(Clone)]
struct Picture {
    kind: String,
    pixels: u64,
    gray: bool,
    alpha: bool,
    bits: u8,
    colors: usize,
}

impl Picture {
    fn real(&self) -> bool {
        !DERIVED.contains(&self.kind.as_str())
    }
}

#[derive(Default)]
struct Measure {
    bytes: u64,
    /// With one thread, and with many.
    seconds: [Option<f64>; 2],
}

#[derive(Default)]
struct Measures {
    images: BTreeMap<String, Picture>,
    /// For each format and encoder, the images.
    encoders: BTreeMap<(String, String), BTreeMap<String, Measure>>,
}

impl Measures {
    fn read(&mut self, text: &str) -> Result<()> {
        let mut lines = text.lines();
        if lines.next() != Some(COLUMNS.join("\t").as_str()) {
            return Err("other columns are expected".into());
        }
        for line in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            let [
                format,
                encoder,
                threads,
                image,
                pixels,
                gray,
                alpha,
                bits,
                colors,
                bytes,
                seconds,
            ] = fields[..]
            else {
                return Err(format!("wrong line: {line}").into());
            };
            let picture = Picture {
                kind: image.split('-').next().unwrap_or_default().to_owned(),
                pixels: pixels.parse()?,
                gray: gray.parse()?,
                alpha: alpha.parse()?,
                bits: bits.parse()?,
                colors: colors.parse()?,
            };
            self.images.insert(image.to_owned(), picture);
            let key = (format.to_owned(), encoder.to_owned());
            let bytes = bytes.parse()?;
            let measure = self
                .encoders
                .entry(key)
                .or_default()
                .entry(image.to_owned())
                .or_insert_with(|| Measure {
                    bytes,
                    ..Measure::default()
                });
            if measure.bytes != bytes {
                return Err(format!("{format}, {encoder}, {image}: two sizes").into());
            }
            let seconds: f64 = seconds.parse()?;
            let many = threads != "1";
            if many && !THREADED.iter().any(|name| encoder.starts_with(name)) {
                continue;
            }
            let shortest = &mut measure.seconds[usize::from(many)];
            *shortest = Some(shortest.map_or(seconds, |s| s.min(seconds)));
        }
        Ok(())
    }

    /// The images that a format stores and that a condition accepts.
    fn choose(&self, format: &str, accept: impl Fn(&Picture) -> bool) -> BTreeSet<&str> {
        let measured: BTreeSet<&String> = self
            .encoders
            .iter()
            .filter(|((f, _), _)| f == format)
            .flat_map(|(_, images)| images.keys())
            .collect();
        self.images
            .iter()
            .filter(|(name, picture)| measured.contains(name) && accept(picture))
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// Bytes and seconds of an encoder on some images.
    fn sum(&self, format: &str, encoder: &str, images: &BTreeSet<&str>) -> Result<Row> {
        let missing = || format!("{format}, {encoder}: not measured on every image");
        let key = (format.to_owned(), encoder.to_owned());
        let measured = self.encoders.get(&key).ok_or_else(missing)?;
        let mut row = Row {
            name: encoder.to_owned(),
            bytes: 0,
            seconds: [Some(0.0); 2],
        };
        for &image in images {
            let measure = measured.get(image).ok_or_else(missing)?;
            row.bytes += measure.bytes;
            for (sum, seconds) in row.seconds.iter_mut().zip(measure.seconds) {
                *sum = sum.zip(seconds).map(|(a, b)| a + b);
            }
        }
        Ok(row)
    }

    fn pixels(&self, images: &BTreeSet<&str>) -> u64 {
        images.iter().map(|&image| self.images[image].pixels).sum()
    }

    /// The rows of the encoders of a format, and those of our other formats
    /// that give an idea of the difference.
    fn encoders(&self, format: &str, images: &BTreeSet<&str>) -> Result<String> {
        let mut rows = Vec::new();
        for (f, encoder) in self.encoders.keys() {
            if f == format && !encoder.contains(", preset ") {
                rows.push(self.sum(format, encoder, images)?);
            }
        }
        let others: &[(&str, u8)] = match format {
            "WebP" => &[("PNG", 5), ("PNG", 9)],
            "QOI" => &[("PNG", 0), ("WebP", 0)],
            // WebP stores only 8 bits.
            "JPEG 2000" if images.iter().all(|&i| self.images[i].bits == 8) => {
                &[("PNG", 5), ("PNG", 9), ("WebP", 5), ("WebP", 9)]
            }
            "JPEG 2000" => &[("PNG", 5), ("PNG", 9)],
            _ => &[],
        };
        for (other, effort) in others {
            let mut row = self.sum(other, &format!("bit-perfect, effort {effort}"), images)?;
            row.name = format!("bit-perfect {other}, effort {effort}");
            rows.push(row);
        }
        Ok(self.table(rows, images))
    }

    fn table(&self, mut rows: Vec<Row>, images: &BTreeSet<&str>) -> String {
        rows.sort_by(|a, b| {
            let time = |row: &Row| row.seconds[0].unwrap_or(f64::INFINITY);
            a.bytes.cmp(&b.bytes).then(time(a).total_cmp(&time(b)))
        });
        let pixels = self.pixels(images);
        let count = images.len();
        let mut text = format!(
            "{count} image{}, {} megapixels:\n\n",
            if count == 1 { "" } else { "s" },
            number(pixels as f64 / 1e6)
        );
        text += "| Encoder | Total, MB | Bits per pixel | Seconds, 16 threads | Seconds, one thread | Megapixels per second, one thread |\n";
        text += "|---|---|---|---|---|---|\n";
        for row in rows {
            let [one, many] = row.seconds;
            let speed = one.map(|s| pixels as f64 / 1e6 / s);
            let _ = writeln!(
                text,
                "| {} | {} | {:.2} | {} | {} | {} |",
                row.name,
                number(row.bytes as f64 / 1e6),
                row.bytes as f64 * 8.0 / pixels as f64,
                or_dash(many),
                or_dash(one),
                or_dash(speed),
            );
        }
        text
    }

    fn presets(&self, format: &str, effort: &str) -> Result<String> {
        let images = self.choose(format, Picture::real);
        let kinds: BTreeSet<&str> = images
            .iter()
            .map(|&i| self.images[i].kind.as_str())
            .collect();
        let mut text = String::from(
            "| Images | Generic | Photo | Picture | Graphics |\n|---|---|---|---|---|\n",
        );
        for kind in kinds {
            let images = self.choose(format, |p| p.kind == kind);
            let _ = write!(text, "| {kind} |");
            for preset in PRESETS {
                let row = self.sum(
                    format,
                    &format!("bit-perfect, effort {effort}{preset}"),
                    &images,
                )?;
                let _ = write!(
                    text,
                    " {} MB, {} s |",
                    number(row.bytes as f64 / 1e6),
                    or_dash(row.seconds[0])
                );
            }
            text.push('\n');
        }
        Ok(text)
    }

    /// Some efforts of every format, on the images that all of them store.
    fn summary(&self) -> Result<String> {
        let images = self.choose("QOI", Picture::real);
        let mut rows = Vec::new();
        for (format, encoder) in self.encoders.keys() {
            let Some(settings) = encoder.strip_prefix("bit-perfect") else {
                continue;
            };
            if ["", ", effort 0", ", effort 5", ", effort 9"].contains(&settings) {
                let mut row = self.sum(format, encoder, &images)?;
                row.name = format!("bit-perfect {format}{settings}");
                rows.push(row);
            }
        }
        for (format, encoder) in [
            ("PNG", "libpng 1.6.50, level 9"),
            ("WebP", "libwebp 1.6, lossless level 9"),
            ("JPEG 2000", "OpenJPEG 2.5, defaults"),
        ] {
            rows.push(self.sum(format, encoder, &images)?);
        }
        Ok(self.table(rows, &images))
    }

    fn named(&self, name: &str) -> Result<String> {
        if name == "summary" {
            return self.summary();
        }
        // Some names of formats have a space.
        let mut formats = self.encoders.keys().map(|(format, _)| format);
        let (format, what) = formats
            .find_map(|f| Some((f, name.strip_prefix(f.as_str())?.strip_prefix(' ')?)))
            .ok_or("no such format")?;
        if let Some(effort) = what.strip_prefix("presets ") {
            return self.presets(format, effort);
        }
        let images = match what.split_once(' ') {
            Some(("kind", kind)) => self.choose(format, |p| p.kind == kind),
            _ => {
                let accept: fn(&Picture) -> bool = match what {
                    "all" => |_| true,
                    "alpha" => |p| p.alpha,
                    "gray" => |p| p.gray,
                    "few-colors" => |p| p.colors <= 256,
                    "16-bit" => |p| p.bits == 16,
                    _ => return Err("unknown name".into()),
                };
                self.choose(format, |p| p.real() && accept(p))
            }
        };
        if images.is_empty() {
            return Err("no images".into());
        }
        self.encoders(format, &images)
    }
}

struct Row {
    name: String,
    bytes: u64,
    seconds: [Option<f64>; 2],
}

/// With at least three digits.
fn number(value: f64) -> String {
    match value {
        ..1.0 => format!("{value:.3}"),
        1.0..10.0 => format!("{value:.2}"),
        10.0..1000.0 => format!("{value:.1}"),
        _ => format!("{value:.0}"),
    }
}

fn or_dash(value: Option<f64>) -> String {
    value.map_or_else(|| "–".to_owned(), number)
}

fn main() -> Result<()> {
    const START: &str = "<!-- table ";
    const END: &str = "<!-- end -->";
    let (tables, documents): (Vec<String>, Vec<String>) = std::env::args()
        .skip(1)
        .partition(|path| path.ends_with(".tsv"));
    let mut measures = Measures::default();
    for path in &tables {
        let read = measures.read(&fs::read_to_string(path)?);
        read.map_err(|e| format!("{path}: {e}"))?;
    }
    for path in &documents {
        let text = fs::read_to_string(path)?;
        let mut written = String::new();
        let mut rest = text.as_str();
        while let Some(start) = rest.find(START) {
            let (before, after) = rest.split_at(start + START.len());
            let (name, after) = after.split_once(" -->").ok_or("a comment does not end")?;
            let (_, after) = after.split_once(END).ok_or("a table does not end")?;
            let table = measures.named(name);
            let table = table.map_err(|e| format!("{path}: {name}: {e}"))?;
            written += &format!("{before}{name} -->\n{table}\n{END}");
            rest = after;
        }
        written += rest;
        fs::write(path, written)?;
    }
    Ok(())
}

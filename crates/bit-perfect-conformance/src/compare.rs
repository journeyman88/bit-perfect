// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What the `compare_*` examples share: their arguments, the images, and the
//! measurement of size and time.
//!
//! The arguments are PNG files or directories that contain them; without any,
//! the images are those of [`images::benchmark`]. The kind of an image is the
//! part of its name before the first `-`. The options are:
//!
//! - `-o`: only our encoder;
//! - `-v`: decodes our files with the reference implementation, outside the
//!   time measured, and checks them;
//! - `-p PRESET`: `generic`, `photo`, `picture` or `graphics`;
//! - `-e EFFORTS`: digits, such as `159`;
//! - `-n TEXT`: only the encoders whose name contains it;
//! - `-r ROUNDS`: encodes each image several times, and the shortest time
//!   counts;
//! - `-d`: adds the images of [`derive()`];
//! - `-t FILE`: writes also a table with a row for each encoder and image. It
//!   leaves out the encoders of the other formats, which have their own.
//!
//! The time goes from the pixels in memory to the whole file in memory. Reading
//! the images is not part of it, nor is giving the pixels the form that another
//! library takes, nor freeing the files.
//!
//! The variable `RAYON_NUM_THREADS` sets the number of threads.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use bit_perfect_core::{ChannelLayout, Effort, EncodeOptions, ImageEncoder, Metadata, Preset};

use crate::images::{self, Image, SampleBuf};
use crate::libpng;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
/// Encodes an image as many times as asked, and gives the file and the
/// shortest time in seconds.
type Encode = Box<dyn Fn(&Image, u32) -> Result<(Vec<u8>, f64)>>;
type Decode = fn(&[u8]) -> std::result::Result<Image, String>;

/// What the command line asks.
pub struct Arguments {
    /// Also the encoders of other libraries.
    pub others: bool,
    /// Also our encoders of other formats.
    pub other_formats: bool,
    pub preset: Preset,
    pub efforts: Vec<Effort>,
    pub rounds: u32,
    pub samples: Vec<(String, Image)>,
    verify: bool,
    name: String,
    table: Option<PathBuf>,
}

impl Arguments {
    /// Reads the arguments of the program.
    pub fn read(rounds: u32) -> Result<Self> {
        let mut read = Self {
            others: true,
            other_formats: true,
            preset: Preset::Generic,
            efforts: Vec::new(),
            rounds,
            samples: Vec::new(),
            verify: false,
            name: String::new(),
            table: None,
        };
        let mut efforts = String::from("0123456789");
        let mut derived = false;
        let mut arguments = std::env::args().skip(1);
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "-o" => read.others = false,
                "-v" => read.verify = true,
                "-d" => derived = true,
                "-p" => {
                    read.preset = match arguments.next().as_deref() {
                        Some("generic") => Preset::Generic,
                        Some("photo") => Preset::Photo,
                        Some("picture") => Preset::Picture,
                        Some("graphics") => Preset::Graphics,
                        _ => return Err("-p needs generic, photo, picture or graphics".into()),
                    }
                }
                "-e" => efforts = arguments.next().ok_or("-e needs digits, such as 159")?,
                "-n" => read.name = arguments.next().ok_or("-n needs a text")?,
                "-r" => read.rounds = arguments.next().ok_or("-r needs a number")?.parse()?,
                "-t" => read.table = Some(arguments.next().ok_or("-t needs a file")?.into()),
                option if option.starts_with('-') => {
                    return Err(format!("unknown option {option}").into());
                }
                path => {
                    for file in files(Path::new(path))? {
                        let name = file.file_stem().unwrap_or_default().to_string_lossy();
                        let image = libpng::decode(&std::fs::read(&file)?)
                            .map_err(|e| format!("{}: {e}", file.display()))?;
                        read.samples.push((name.into_owned(), image));
                    }
                }
            }
        }
        for digit in efforts.bytes() {
            read.efforts.push(Effort::new(digit.wrapping_sub(b'0'))?);
        }
        if read.rounds == 0 {
            return Err("-r needs at least 1".into());
        }
        read.other_formats = read.others && read.table.is_none();
        if read.samples.is_empty() {
            read.samples = images::benchmark()
                .into_iter()
                .map(|(name, image)| (name.to_owned(), image))
                .collect();
        }
        if derived {
            let made: Vec<_> = read
                .samples
                .iter()
                .flat_map(|(n, i)| derive(n, i))
                .collect();
            read.samples.extend(made);
        }
        Ok(read)
    }

    /// Leaves out the images that need 16 bits, and says how many they are.
    pub fn only_8_bits(&mut self) {
        let before = self.samples.len();
        self.samples.retain(|(_, image)| image.fits_8_bits());
        if self.samples.len() < before {
            println!(
                "{} images need 16 bits: left out",
                before - self.samples.len()
            );
        }
    }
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

fn kind(name: &str) -> &str {
    name.split('-').next().unwrap_or_default()
}

/// The encoders to compare, with the names that they have in the tables: the
/// library, a comma and its settings.
#[derive(Default)]
pub struct Encoders(Vec<Entry>);

struct Entry {
    name: String,
    encode: Encode,
    /// What checks the files: only ours have it.
    decode: Option<Decode>,
}

/// The time of `encode` does not include that of `prepare`, nor that of
/// freeing what they give.
fn timed<T>(
    prepare: impl Fn(&Image) -> Result<T> + 'static,
    encode: impl Fn(&Image, &T) -> Result<Vec<u8>> + 'static,
) -> Encode {
    Box::new(move |image, rounds| {
        let input = prepare(image)?;
        let mut shortest = f64::INFINITY;
        let mut last = Vec::new();
        for _ in 0..rounds {
            drop(std::mem::take(&mut last));
            let start = Instant::now();
            let file = encode(image, &input)?;
            shortest = shortest.min(start.elapsed().as_secs_f64());
            last = file;
        }
        Ok((last, shortest))
    })
}

impl Encoders {
    /// The encoder of another library, after what gives the image the form
    /// that it takes.
    pub fn add<T>(
        &mut self,
        name: impl Into<String>,
        prepare: impl Fn(&Image) -> Result<T> + 'static,
        encode: impl Fn(&T) -> Result<Vec<u8>> + 'static,
    ) {
        self.0.push(Entry {
            name: name.into(),
            encode: timed(prepare, move |_, input| encode(input)),
            decode: None,
        });
    }

    /// One of our encoders, and a decoder to check its files.
    pub fn add_ours(
        &mut self,
        name: impl Into<String>,
        encoder: impl ImageEncoder + 'static,
        options: EncodeOptions,
        decode: Decode,
    ) {
        self.0.push(Entry {
            name: name.into(),
            encode: timed(
                |_| Ok(()),
                move |image, ()| {
                    Ok(encoder.encode(image.view(), &Metadata::default(), &options)?)
                },
            ),
            decode: Some(decode),
        });
    }

    /// The encoder of the example, at each effort asked.
    pub fn add_efforts<E: ImageEncoder + 'static>(
        &mut self,
        arguments: &Arguments,
        encoder: impl Fn() -> E,
        decode: Decode,
    ) {
        let preset = match arguments.preset {
            Preset::Generic => String::new(),
            preset => format!(", preset {preset:?}"),
        };
        for &effort in &arguments.efforts {
            let options = EncodeOptions::default()
                .with_effort(effort)
                .with_preset(arguments.preset);
            let name = format!("bit-perfect, effort {}{preset}", effort.level());
            self.add_ours(name, encoder(), options, decode);
        }
    }

    /// Encodes everything and prints, for each encoder, the bytes of each kind
    /// of image, their sum, the seconds and the millions of pixels per second.
    pub fn run(&self, arguments: &Arguments, format: &str) -> Result<()> {
        let samples = &arguments.samples;
        let chosen = |entry: &&Entry| entry.name.contains(&arguments.name);
        let entries: Vec<&Entry> = self.0.iter().filter(chosen).collect();
        let mut table = match &arguments.table {
            Some(path) => {
                let mut file = File::create(path)?;
                writeln!(file, "{}", COLUMNS.join("\t"))?;
                Some(file)
            }
            None => None,
        };
        let threads = match std::env::var("RAYON_NUM_THREADS") {
            Ok(count) => count.parse()?,
            Err(_) => std::thread::available_parallelism()?.get(),
        };
        let traits: Vec<Traits> = samples.iter().map(|(_, image)| Traits::of(image)).collect();
        let kinds: BTreeMap<&str, usize> = samples.iter().map(|(n, _)| (kind(n), 0)).collect();
        let pixels: u64 = samples.iter().map(|(_, image)| pixels(image)).sum();
        let width = self
            .0
            .iter()
            .map(|entry| entry.name.len())
            .max()
            .unwrap_or(0);

        print!("{:width$}", "");
        for kind in kinds.keys() {
            print!("{kind:>11}");
        }
        println!("{:>12}{:>9}{:>9}", "total", "seconds", "Mpx/s");
        for Entry {
            name,
            encode,
            decode,
        } in entries
        {
            let mut totals = kinds.clone();
            let mut seconds = 0.0;
            for ((sample, image), traits) in samples.iter().zip(&traits) {
                let (file, shortest) = encode(image, arguments.rounds)
                    .map_err(|e| format!("{name}: {sample}: {e}"))?;
                seconds += shortest;
                *totals.entry(kind(sample)).or_default() += file.len();
                if arguments.verify
                    && let Some(decode) = decode
                {
                    let decoded = decode(&file).map_err(|e| format!("{name}: {sample}: {e}"))?;
                    if decoded.rgba16() != image.rgba16() {
                        return Err(format!("{name}: {sample} is not lossless").into());
                    }
                }
                if let Some(table) = &mut table {
                    writeln!(
                        table,
                        "{format}\t{name}\t{threads}\t{sample}\t{}\t{}\t{}\t{}\t{}\t{}\t{shortest:.6}",
                        pixels_text(image),
                        traits.gray,
                        traits.alpha,
                        traits.bits,
                        traits.colors,
                        file.len(),
                    )?;
                }
            }
            print!("{name:width$}");
            for total in totals.values() {
                print!("{total:>11}");
            }
            let total: usize = totals.values().sum();
            let speed = pixels as f64 / 1e6 / seconds;
            println!("{total:>12}{seconds:>9.2}{speed:>9.1}");
        }
        Ok(())
    }
}

/// The columns of the table of `-t`.
pub const COLUMNS: [&str; 11] = [
    "format", "encoder", "threads", "image", "pixels", "gray", "alpha", "bits", "colors", "bytes",
    "seconds",
];

fn pixels(image: &Image) -> u64 {
    u64::from(image.width) * u64::from(image.height)
}

fn pixels_text(image: &Image) -> String {
    pixels(image).to_string()
}

/// Properties of the pixels, whatever the form in which they are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Traits {
    /// Every color is gray.
    pub gray: bool,
    /// Some pixel is not opaque.
    pub alpha: bool,
    /// 8 if they store the image exactly, or 16.
    pub bits: u8,
    /// The distinct colors, counted up to 257.
    pub colors: usize,
}

impl Traits {
    #[must_use]
    pub fn of(image: &Image) -> Self {
        let mut pixels = image.rgba16();
        let gray = pixels.iter().all(|&[r, g, b, _]| r == g && g == b);
        let alpha = pixels.iter().any(|p| p[3] != u16::MAX);
        pixels.sort_unstable();
        pixels.dedup();
        Self {
            gray,
            alpha,
            bits: if image.fits_8_bits() { 8 } else { 16 },
            colors: pixels.len().min(257),
        }
    }
}

/// Images made from another, for what real images are rare. They have kinds
/// of their own:
///
/// - `gray`: a photograph in gray, as BT.601 weighs the colors;
/// - `palette`: opaque graphics with 256 colors chosen by median cut, without
///   dithering;
/// - `12bit`: a 16-bit photograph with the 12 highest bits, spread over the
///   whole range by repeating them, as when 12 bits are scaled to 16;
/// - `12bitlow`: the same 12 bits as numbers from 0 to 4095, as many cameras
///   and scanners store them.
#[must_use]
pub fn derive(name: &str, image: &Image) -> Vec<(String, Image)> {
    let made = |kind: &str, image: Image| (format!("{kind}-{name}"), image);
    let with = |layout, samples| Image {
        layout,
        samples,
        ..*image
    };
    match (kind(name), &image.samples) {
        ("photo", SampleBuf::U8(samples)) if image.layout == ChannelLayout::Rgb => {
            let gray = samples.as_chunks().0.iter().map(|&[r, g, b]| {
                let [r, g, b] = [r, g, b].map(u32::from);
                u8::try_from((299 * r + 587 * g + 114 * b + 500) / 1000).expect("an average")
            });
            let gray = with(ChannelLayout::Gray, SampleBuf::U8(gray.collect()));
            vec![made("gray", gray)]
        }
        ("graphics", SampleBuf::U8(_)) if !Traits::of(image).alpha => {
            let pixels: Vec<[u8; 3]> = image
                .rgba16()
                .iter()
                .map(|&[r, g, b, _]| [r, g, b].map(|v| v.to_be_bytes()[0]))
                .collect();
            let reduced = median_cut(&pixels).concat();
            vec![made(
                "palette",
                with(ChannelLayout::Rgb, SampleBuf::U8(reduced)),
            )]
        }
        ("photo" | "photo16", SampleBuf::U16(samples)) => {
            let make = |f: fn(u16) -> u16| {
                let samples = samples.iter().map(|&v| f(v >> 4)).collect();
                with(image.layout, SampleBuf::U16(samples))
            };
            vec![
                made("12bit", make(|v| v << 4 | v >> 8)),
                made("12bitlow", make(|v| v)),
            ]
        }
        _ => Vec::new(),
    }
}

/// The pixels with at most 256 colors: the box of colors with the widest side
/// is divided at its median until there are enough, and each becomes its
/// average.
fn median_cut(pixels: &[[u8; 3]]) -> Vec<[u8; 3]> {
    let mut counts: BTreeMap<[u8; 3], u64> = BTreeMap::new();
    for &pixel in pixels {
        *counts.entry(pixel).or_default() += 1;
    }
    if counts.len() <= 256 {
        return pixels.to_vec();
    }
    // The widest channel and its width.
    let widest = |colors: &[([u8; 3], u64)]| -> (u8, usize) {
        let width = |c: usize| {
            let values = colors.iter().map(|(color, _)| color[c]);
            values.clone().max().unwrap_or(0) - values.min().unwrap_or(0)
        };
        let widths = [0, 1, 2].map(|c| (width(c), c));
        widths.into_iter().max().unwrap_or((0, 0))
    };
    let mut boxes: Vec<Vec<([u8; 3], u64)>> = vec![counts.into_iter().collect()];
    while boxes.len() < 256 {
        let next = (0..boxes.len()).max_by_key(|&i| (widest(&boxes[i]).0, usize::MAX - i));
        let mut colors = boxes.swap_remove(next.expect("there is always one"));
        let (_, channel) = widest(&colors);
        colors.sort_by_key(|(color, _)| (color[channel], *color));
        let half = colors.iter().map(|(_, count)| count).sum::<u64>() / 2;
        let mut before = 0;
        let middle = colors.iter().position(|(_, count)| {
            before += count;
            before > half
        });
        // Both parts have at least one color.
        let middle = middle.unwrap_or(0).clamp(1, colors.len() - 1);
        let above = colors.split_off(middle);
        boxes.extend([colors, above]);
    }
    let mut nearest = BTreeMap::new();
    for colors in &boxes {
        let count: u64 = colors.iter().map(|(_, count)| count).sum();
        let average = [0, 1, 2].map(|c| {
            let sum: u64 = colors.iter().map(|(v, n)| u64::from(v[c]) * n).sum();
            u8::try_from((sum + count / 2) / count).expect("an average")
        });
        nearest.extend(colors.iter().map(|(color, _)| (*color, average)));
    }
    pixels.iter().map(|pixel| nearest[pixel]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_images_have_the_traits_of_their_kind() {
        let mut kinds = Vec::new();
        for (name, image) in images::benchmark() {
            // The generated screen shot stands for the graphics.
            let name = name.replace("screen", "graphics");
            for (name, made) in derive(&name, &image) {
                let traits = Traits::of(&made);
                assert_eq!((made.width, made.height), (image.width, image.height));
                let kind = kind(&name).to_owned();
                match kind.as_str() {
                    "gray" => assert!(traits.gray && traits.bits == 8),
                    "palette" => assert!(traits.colors <= 256),
                    _ => assert_eq!(traits.bits, 16),
                }
                if kind == "12bitlow" {
                    let SampleBuf::U16(samples) = &made.samples else {
                        panic!("16 bits");
                    };
                    assert!(samples.iter().all(|&v| v < 4096));
                }
                kinds.push(kind);
            }
        }
        for kind in ["gray", "12bit", "12bitlow"] {
            assert!(kinds.iter().any(|k| k == kind), "{kind}: {kinds:?}");
        }
    }

    #[test]
    fn median_cut_keeps_few_colors() {
        let few = [[1, 2, 3], [4, 5, 6], [1, 2, 3]];
        assert_eq!(median_cut(&few), few);
        let many: Vec<[u8; 3]> = (0..=255_u8)
            .flat_map(|a| (0..4).map(move |b| [a, b * 60, a ^ 0x55]))
            .collect();
        let mut reduced = median_cut(&many);
        assert_eq!(reduced.len(), many.len());
        reduced.sort_unstable();
        reduced.dedup();
        assert!((200..=256).contains(&reduced.len()), "{}", reduced.len());
    }
}

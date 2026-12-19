// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compression of the pixels of an image, once they are transformed.

use bit_perfect_core::primitives::bits::{BitWriter, Bits};
use bit_perfect_core::primitives::parallel;

use crate::cache::{self, MISS};
use crate::cluster::{Areas, Clustering};
use crate::code::Code;
use crate::histogram::Alphabets;
use crate::matcher::{Matches, Search};
use crate::nearby::DistanceCodes;
use crate::parse::{self, Image};
use crate::source::{Argb, OPAQUE};
use crate::token::{DISTANCE_SYMBOLS, LENGTH_SYMBOLS, Token, extra_bits, prefixed};

/// How much work to do on an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    pub search: Search,
    /// The sizes of the cache to try, in bits.
    pub caches: &'static [u32],
    /// How many times, at most, the tokens are chosen again for the codes
    /// obtained.
    pub passes: u32,
    /// Nothing to use the same codes everywhere.
    pub areas: Option<Clustering>,
    /// Looks for codes that are easier to describe.
    pub thorough: bool,
}

/// For the small images that describe the main one.
const DETAILS: Work = Work {
    search: Search {
        nearby: 16,
        depth: 32,
        nice: 256,
    },
    caches: &[0, 1, 2, 3, 4, 5, 6],
    passes: 2,
    areas: None,
    thorough: true,
};

/// The stream of one of the small images that describe the main one.
pub fn details(pixels: &[Argb], width: u32, single_thread: bool) -> Bits {
    compress(pixels, width, &DETAILS, false, single_thread)
}

/// The stream of the main image.
pub fn main_image(pixels: &[Argb], width: u32, work: &Work, single_thread: bool) -> Bits {
    compress(pixels, width, work, true, single_thread)
}

fn compress(pixels: &[Argb], width: u32, work: &Work, is_main: bool, single_thread: bool) -> Bits {
    let distances = DistanceCodes::new(width);
    let matches = Matches::find(pixels, &distances, work.search, single_thread);
    let mut tokens = parse::lazy(pixels, &matches);
    let width = width as usize;
    let mut best: Option<Plan> = None;
    for pass in 0..=work.passes {
        let cache_bits = choose_cache(pixels, &tokens, work.caches, single_thread);
        let hits = cache::hits(pixels, cache_bits);
        use_cache(&mut tokens, pixels, &hits);
        let plan = Plan::new(
            tokens,
            (pixels.len(), width),
            cache_bits,
            work,
            single_thread,
        );
        let is_last = pass == work.passes || best.as_ref().is_some_and(|b| b.size <= plan.size);
        tokens = if is_last {
            Vec::new()
        } else {
            let image = Image {
                pixels,
                width,
                matches: &matches,
                hits: &hits,
                alphabets: Alphabets::new(cache_bits),
            };
            parse::cheapest(image, &plan.areas, single_thread)
        };
        if best.as_ref().is_none_or(|best| plan.size < best.size) {
            best = Some(plan);
        }
        if is_last {
            break;
        }
    }
    best.expect("there is at least a pass")
        .write(width, is_main)
}

/// Stores the single pixels that are in the cache as their slots.
fn use_cache(tokens: &mut [Token], pixels: &[Argb], hits: &[u16]) {
    let mut position = 0_usize;
    for token in tokens {
        if token.span() == 1 && !matches!(token, Token::Copy { .. }) {
            *token = match hits.get(position) {
                Some(&slot) if slot != MISS => Token::Cached(slot),
                _ => Token::Literal(pixels[position]),
            };
        }
        position += token.span();
    }
}

/// The size of the cache, in bits, that seems to need the least space; on a
/// tie, the first.
fn choose_cache(pixels: &[Argb], tokens: &[Token], sizes: &[u32], single_thread: bool) -> u32 {
    if let [only] = sizes {
        return *only;
    }
    let spaces = parallel::map(sizes, single_thread, |&bits| {
        let mut tokens = tokens.to_vec();
        use_cache(&mut tokens, pixels, &cache::hits(pixels, bits));
        let alphabets = Alphabets::new(bits);
        alphabets.size(&alphabets.histogram(&tokens))
    });
    let best = sizes.iter().zip(spaces).min_by_key(|&(_, space)| space);
    *best.expect("there is a size").0
}

/// All that is needed to write an image.
struct Plan {
    tokens: Vec<Token>,
    cache_bits: u32,
    areas: Areas,
    /// Which group each block uses, if there are several.
    description: Option<Bits>,
    /// The five codes of each group.
    codes: Vec<[Code; 5]>,
    /// In bits.
    size: u64,
}

impl Plan {
    /// The smallest plan for these tokens, with one group or with several.
    fn new(
        tokens: Vec<Token>,
        (count, width): (usize, usize),
        cache_bits: u32,
        work: &Work,
        single_thread: bool,
    ) -> Self {
        let alphabets = Alphabets::new(cache_bits);
        let mut all = vec![Areas::single(alphabets.histogram(&tokens))];
        if let Some(clustering) = &work.areas {
            let size = (width, count / width);
            let bits = clustering.sizes(size);
            all.extend(parallel::map(&bits, single_thread, |&bits| {
                Areas::new(&tokens, size, bits, alphabets, clustering, single_thread)
            }));
        }
        // With a single group, the first is the same.
        let plans = all
            .into_iter()
            .enumerate()
            .filter(|(i, areas)| *i == 0 || areas.histograms.len() > 1)
            .map(|(_, areas)| Self::with_areas(areas, cache_bits, work.thorough, single_thread));
        let mut best = plans
            .min_by_key(|plan| plan.size)
            .expect("there is at least one");
        best.tokens = tokens;
        best
    }

    /// Without the tokens.
    fn with_areas(areas: Areas, cache_bits: u32, thorough: bool, single_thread: bool) -> Self {
        let alphabets = Alphabets::new(cache_bits);
        let description = (areas.histograms.len() > 1).then(|| {
            let pixels: Vec<Argb> = areas
                .groups
                .iter()
                .map(|&group| OPAQUE | Argb::from(group) << 8_u32)
                .collect();
            let columns = u32::try_from(areas.columns).expect("no more than the width");
            details(&pixels, columns, single_thread)
        });
        let codes = parallel::map(&areas.histograms, single_thread, |histogram| {
            alphabets
                .split(histogram)
                .map(|part| Code::new(part, thorough))
        });
        let symbols: u64 = codes.iter().flatten().map(|code| code.size).sum();
        let mut extra = 0_u64;
        for histogram in &areas.histograms {
            let lengths = &histogram[256..256 + LENGTH_SYMBOLS];
            let distances = &histogram[alphabets.distance()..];
            debug_assert_eq!(distances.len(), DISTANCE_SYMBOLS);
            for (symbol, &f) in lengths
                .iter()
                .enumerate()
                .chain(distances.iter().enumerate())
            {
                extra += u64::from(f) * u64::from(extra_bits(symbol));
            }
        }
        Self {
            tokens: Vec::new(),
            cache_bits,
            size: symbols + extra + description.as_ref().map_or(0, Bits::len),
            areas,
            description,
            codes,
        }
    }

    fn write(&self, width: usize, is_main: bool) -> Bits {
        let mut writer = BitWriter::new();
        writer.write(u32::from(self.cache_bits > 0), 1);
        if self.cache_bits > 0 {
            writer.write(self.cache_bits, 4);
        }
        if is_main {
            writer.write(u32::from(self.description.is_some()), 1);
            if let Some(description) = &self.description {
                writer.write(self.areas.bits - 2, 3);
                writer.write_bits(description);
            }
        }
        for code in self.codes.iter().flatten() {
            code.write_description(&mut writer);
        }
        let (mut x, mut y) = (0_usize, 0_usize);
        for &token in &self.tokens {
            let [green, red, blue, alpha, distances] = &self.codes[self.areas.group_at(x, y)];
            match token {
                Token::Literal(pixel) => {
                    let [a, r, g, b] = pixel.to_be_bytes();
                    for (code, value) in [(green, g), (red, r), (blue, b), (alpha, a)] {
                        let (bits, length) = code.get(usize::from(value));
                        writer.write(bits, length);
                    }
                }
                Token::Cached(slot) => {
                    let (bits, length) = green.get(256 + LENGTH_SYMBOLS + usize::from(slot));
                    writer.write(bits, length);
                }
                Token::Copy { length, distance } => {
                    let length = prefixed(u32::from(length));
                    let distance = prefixed(distance);
                    for (code, first, value) in [(green, 256, length), (distances, 0, distance)] {
                        let (bits, length) = code.get(first + value.symbol);
                        writer.write(bits, length);
                        writer.write(value.extra, value.extra_bits);
                    }
                }
            }
            x += token.span();
            if x >= width {
                y += x / width;
                x %= width;
            }
        }
        writer.into_bits()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Noise, argb, decode_parts, mixed};
    use bit_perfect_conformance::vp8l::Decoded;

    const WORK: Work = Work {
        search: Search {
            nearby: 120,
            depth: 64,
            nice: 4096,
        },
        caches: &[0, 4, 8],
        passes: 2,
        areas: None,
        thorough: true,
    };

    /// Compresses the pixels without transforms, and checks them.
    fn round_trip(pixels: &[Argb], width: u32, work: &Work) -> (Decoded, u64) {
        let body = main_image(pixels, width, work, false);
        assert!(body == main_image(pixels, width, work, true));
        let mut header = BitWriter::new();
        header.write(0, 1);
        let height = u32::try_from(pixels.len()).unwrap() / width;
        let decoded = decode_parts(&header.into_bits(), &body, width, height);
        assert!(argb(&decoded) == pixels);
        (decoded, body.len())
    }

    fn clustering(blocks: usize, sizes: u32) -> Work {
        Work {
            areas: Some(Clustering {
                classes: 8,
                rounds: 2,
                blocks,
                sizes,
            }),
            ..WORK
        }
    }

    #[test]
    fn codes_with_few_symbols() {
        let shades = [0, 1, 2, 255, 128, 77, 3];
        for count in 1..=shades.len() {
            let mut noise = Noise(5);
            let pixels: Vec<Argb> = (0..300_u32)
                .map(|_| {
                    let mut channel = || shades[noise.below(7) as usize % count];
                    Argb::from_be_bytes([channel(), channel(), channel(), channel()])
                })
                .collect();
            round_trip(&pixels, 20, &WORK);
        }
    }

    #[test]
    fn every_size_of_the_cache() {
        let pixels = mixed(90, 70);
        for bits in 0..=11_u32 {
            const EACH: [u32; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
            for areas in [None, clustering(50, 1).areas] {
                let work = Work {
                    caches: &EACH[bits as usize..=bits as usize],
                    areas,
                    ..WORK
                };
                assert_eq!(round_trip(&pixels, 90, &work).0.cache_bits, bits);
            }
        }
    }

    #[test]
    fn long_and_overlapping_repetitions() {
        // Noise first: a flat image needs no repetitions, nor bits.
        let mut noise = Noise(8);
        let mut pixels = vec![0xff01_0203; 10_000];
        pixels[..500].fill_with(|| noise.color());
        let (decoded, _) = round_trip(&pixels, 100, &WORK);
        let longest = decoded.copies.iter().map(|copy| copy.length).max();
        assert_eq!(longest, Some(4096));
        assert!(decoded.copies.iter().any(|c| c.distance < c.length));
        // The distance is the period or a multiple.
        let period: Vec<Argb> = (0..57_u32).map(|_| noise.color()).collect();
        let pixels: Vec<Argb> = period.iter().copied().cycle().take(9000).collect();
        let (decoded, _) = round_trip(&pixels, 300, &WORK);
        assert!(!decoded.copies.is_empty());
        assert!(decoded.copies.iter().all(|c| c.distance % 57 == 0));
    }

    #[test]
    fn rows_that_repeat_use_the_code_of_the_one_above() {
        let mut noise = Noise(8);
        let row: Vec<Argb> = (0..400_u32).map(|_| noise.color()).collect();
        let pixels = row.repeat(20);
        let (decoded, _) = round_trip(&pixels, 400, &WORK);
        assert!(decoded.copies.iter().all(|c| c.nearby && c.distance == 400));
    }

    #[test]
    fn areas_with_different_colors_have_different_codes() {
        let mut noise = Noise(2);
        let pixels: Vec<Argb> = (0..256 * 256_u32)
            .map(|i| {
                let base = if i / 256 < 128 { 0 } else { 0x00c0_c0c0 };
                OPAQUE | base | noise.below(16) << 16_u32 | noise.below(16) << 8_u32
            })
            .collect();
        let (one, single) = round_trip(&pixels, 256, &WORK);
        let (two, areas) = round_trip(&pixels, 256, &clustering(1000, 1));
        assert_eq!((one.groups, two.groups), (1, 2));
        assert!(areas < single);
    }

    #[test]
    fn one_group_if_there_is_nothing_to_gain() {
        let mut noise = Noise(2);
        let noise: Vec<Argb> = (0..6000_u32).map(|_| noise.color()).collect();
        for pixels in [noise, vec![7; 6000], vec![7]] {
            let width = if pixels.len() == 1 { 1 } else { 60 };
            let (decoded, size) = round_trip(&pixels, width, &clustering(1000, 3));
            assert_eq!(decoded.groups, 1);
            assert_eq!(size, round_trip(&pixels, width, &WORK).1);
        }
    }

    #[test]
    fn more_groups_than_a_byte_can_number() {
        // Each block has its own 3 colors per channel, all equally likely.
        let side = 32 * 20_u32;
        let mut noise = Noise(4);
        let mut tokens = Vec::new();
        for i in 0..side * side {
            let block = i / side / 32 * 20 + i % side / 32;
            let channel =
                |noise: &mut Noise, shift: u32| (noise.below(3) * 85 + (block >> shift) * 7) % 256;
            let color = channel(&mut noise, 0) << 16_u32
                | channel(&mut noise, 2) << 8_u32
                | channel(&mut noise, 4);
            tokens.push(Token::Literal(OPAQUE | color));
        }
        let alphabets = Alphabets::new(0);
        let mut histograms = vec![vec![0_u32; alphabets.len()]; 400];
        let mut pixels = Vec::new();
        for (i, &token) in (0_usize..).zip(&tokens) {
            let side = side as usize;
            let block = i / side / 32 * 20 + i % side / 32;
            alphabets.symbols(token, |symbol| histograms[block][symbol] += 1);
            if let Token::Literal(pixel) = token {
                pixels.push(pixel);
            }
        }
        // Without the joining, which would leave fewer.
        let areas = Areas {
            bits: 5,
            columns: 20,
            groups: (0..400).collect(),
            histograms,
        };
        let mut plan = Plan::with_areas(areas, 0, true, false);
        plan.tokens = tokens;
        let body = plan.write(side as usize, true);
        let mut header = BitWriter::new();
        header.write(0, 1);
        let decoded = decode_parts(&header.into_bits(), &body, side, side);
        assert_eq!(decoded.groups, 400);
        assert!(argb(&decoded) == pixels);
    }

    #[test]
    fn the_size_of_a_plan_is_the_one_written() {
        for (width, height) in [(1, 1), (60, 50), (130, 99)] {
            let pixels = mixed(width, height);
            for work in [WORK, clustering(200, 2)] {
                let matches =
                    Matches::find(&pixels, &DistanceCodes::new(width), work.search, false);
                let tokens = parse::lazy(&pixels, &matches);
                let size = (pixels.len(), width as usize);
                let plan = Plan::new(tokens, size, 0, &work, false);
                // The bits for the cache and, with more groups, for the size of
                // the blocks.
                let fixed = if plan.description.is_some() { 5 } else { 2 };
                assert_eq!(plan.write(width as usize, true).len(), plan.size + fixed);
            }
        }
    }
}

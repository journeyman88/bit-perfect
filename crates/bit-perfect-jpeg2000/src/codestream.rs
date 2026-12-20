// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The codestream: markers (annex A), tiles and their packets.

use bit_perfect_core::primitives::parallel;

use crate::tile::{self, Declaration, Depth, Settings, Style, Tile, TooFewGuardBits, Work};
use crate::wavelet::Plane;

/// Samples coded at once, when there are several tiles. Only for memory: the
/// result does not depend on it.
const PIXELS_AT_ONCE: usize = if cfg!(test) { 1 << 14 } else { 1 << 25 };
/// The most tiles that the format allows.
const MAX_TILES: u64 = 65535;

/// The components of an image: one plane for each, with the level shift.
pub struct Components {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub planes: Vec<Vec<i32>>,
}

/// The side of the tiles, as a logarithm, or one tile.
pub type TileSize = Option<u8>;

/// True if a grid of tiles has a sense for this image: more than one tile,
/// and not too many.
pub fn can_split(width: u32, height: u32, size: u8) -> bool {
    let count = |side: u32| u64::from(side).div_ceil(1 << size);
    (2..=MAX_TILES).contains(&(count(width) * count(height)))
}

/// Encodes a codestream in the smallest way among those of `work`.
pub fn encode(
    image: &Components,
    tile_size: TileSize,
    work: &Work,
    single_thread: bool,
) -> Vec<u8> {
    for guard_bits in 2..=7 {
        let depth = Depth {
            bit_depth: image.bit_depth,
            guard_bits,
        };
        if let Ok(tiles) = encode_tiles(image, tile_size, work, depth, single_thread) {
            return write(image, tile_size, &tiles, depth, single_thread);
        }
    }
    unreachable!("samples of 16 bits never need so many planes")
}

fn encode_tiles(
    image: &Components,
    tile_size: TileSize,
    work: &Work,
    depth: Depth,
    single_thread: bool,
) -> Result<Vec<Tile>, TooFewGuardBits> {
    let Some(size) = tile_size else {
        let whole = (0..image.planes.len())
            .map(|i| cut(image, i, (0, 0), (image.width, image.height)))
            .collect();
        return Ok(vec![tile::encode(whole, work, depth, single_thread)?]);
    };
    let count = |side: u32| side.div_ceil(1 << size);
    let places: Vec<(u32, u32)> = (0..count(image.height))
        .flat_map(|y| (0..count(image.width)).map(move |x| (x << size, y << size)))
        .collect();
    let at_once = (PIXELS_AT_ONCE >> (2 * u32::from(size))).max(1);
    let mut tiles = Vec::with_capacity(places.len());
    for places in places.chunks(at_once) {
        let coded = parallel::map(places, single_thread, |&(x, y)| {
            let end = |start: u32, side: u32| side.min(start.saturating_add(1 << size));
            let planes = (0..image.planes.len())
                .map(|i| {
                    cut(
                        image,
                        i,
                        (x, y),
                        (end(x, image.width), end(y, image.height)),
                    )
                })
                .collect();
            tile::encode(planes, work, depth, single_thread)
        });
        for tile in coded {
            tiles.push(tile?);
        }
    }
    Ok(tiles)
}

/// The part of a component from one corner to the other, excluded.
fn cut(image: &Components, component: usize, from: (u32, u32), to: (u32, u32)) -> Plane {
    let plane = &image.planes[component];
    let columns = from.0 as usize..to.0 as usize;
    let data = if columns.len() == image.width as usize {
        let stride = columns.len();
        plane[from.1 as usize * stride..to.1 as usize * stride].to_vec()
    } else {
        plane
            .chunks_exact(image.width as usize)
            .take(to.1 as usize)
            .skip(from.1 as usize)
            .flat_map(|row| &row[columns.clone()])
            .copied()
            .collect()
    };
    Plane {
        x0: from.0,
        y0: from.1,
        width: columns.len(),
        height: (to.1 - from.1) as usize,
        data,
    }
}

impl Settings {
    /// The markers COD and QCD, and those of the components that need others.
    fn write(&self, depth: Depth, data: &mut Vec<u8>) {
        data.extend([0xff, 0x52, 0, 12]);
        // The largest precincts, progression by layer, one layer.
        data.extend([0, 0, 0, 1, u8::from(self.color_transform)]);
        write_style(self.style, data);
        let levels = self.style.levels;
        data.extend([0xff, 0x5c, 0, 4 + 3 * levels]);
        write_exponents(levels, depth, data);
        let declared = vec![self.style; self.components.len()];
        self.write_components(&declared, depth, data);
    }

    /// The markers COC and QCC of the components that differ from what is
    /// declared.
    fn write_components(&self, declared: &[Style], depth: Depth, data: &mut Vec<u8>) {
        for (component, (&style, declared)) in (0_u8..).zip(self.components.iter().zip(declared)) {
            if style != *declared {
                data.extend([0xff, 0x53, 0, 9, component, 0]);
                write_style(style, data);
            }
            let levels = style.levels;
            if levels != declared.levels {
                data.extend([0xff, 0x5d, 0, 5 + 3 * levels, component]);
                write_exponents(levels, depth, data);
            }
        }
    }
}

fn write_style(style: Style, data: &mut Vec<u8>) {
    let Style { levels, block } = style;
    // No special modes, and the integer wavelet.
    data.extend([levels, block.0 - 2, block.1 - 2, 0, 1]);
}

/// The exponents of every band. The standard allows more of them than a
/// component needs, but some decoders do not.
fn write_exponents(levels: u8, depth: Depth, data: &mut Vec<u8>) {
    let [low, details @ ..] = depth.exponents().map(|e| e << 3_u32);
    data.extend([depth.guard_bits << 5_u32, low]);
    for _ in 0..levels {
        data.extend(details);
    }
}

/// How many of the most common settings are tried for the main header.
const MAIN_SETTINGS: usize = 4;

/// The settings for the main header: those that make the tiles smallest, among
/// the most common ones. Of several, the first.
fn main_settings(tiles: &[Tile], single_thread: bool) -> Settings {
    let chosen = parallel::map(tiles, single_thread, |tile| tile.choose(None).1);
    let mut kinds: Vec<(usize, Settings)> = Vec::new();
    for settings in chosen {
        match kinds.iter_mut().find(|(_, kind)| *kind == settings) {
            Some((count, _)) => *count += 1,
            None => kinds.push((1, settings)),
        }
    }
    // Stable, so that a tie keeps the order.
    kinds.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    if tiles.len() > 1 {
        kinds.truncate(MAIN_SETTINGS);
        let total = |settings: &Settings| -> usize {
            let sizes = parallel::map(tiles, single_thread, |tile| tile.choose(Some(settings)).0);
            sizes.into_iter().sum()
        };
        kinds.sort_by_cached_key(|(_, settings)| total(settings));
    }
    kinds.swap_remove(0).1
}

fn write(
    image: &Components,
    tile_size: TileSize,
    tiles: &[Tile],
    depth: Depth,
    single_thread: bool,
) -> Vec<u8> {
    let main = main_settings(tiles, single_thread);
    let mut data = vec![0xff, 0x4f];
    let components = u16::try_from(image.planes.len()).expect("at most four");
    data.extend([0xff, 0x51]);
    data.extend((38 + 3 * components).to_be_bytes());
    data.extend([0, 0]);
    let side = |side: u32| tile_size.map_or(side, |size| 1 << size);
    for value in [
        image.width,
        image.height,
        0,
        0,
        side(image.width),
        side(image.height),
        0,
        0,
    ] {
        data.extend(value.to_be_bytes());
    }
    data.extend(components.to_be_bytes());
    for _ in 0..components {
        data.extend([image.bit_depth - 1, 1, 1]);
    }
    main.write(depth, &mut data);

    for (index, tile) in (0_u16..).zip(tiles) {
        let (_, settings, declaration) = tile.choose(Some(&main));
        let mut header = Vec::new();
        match declaration {
            Declaration::Differences => {
                settings.write_components(&main.components, depth, &mut header);
            }
            Declaration::Whole => settings.write(depth, &mut header),
        }
        let packets = tile.packets(&settings);
        let body: usize = packets.iter().map(|packet| packet.len()).sum();
        data.extend([0xff, 0x90, 0, 10]);
        data.extend(index.to_be_bytes());
        // Only an image with a single tile can need more than 32 bits; 0
        // means that the tile goes on to the end.
        let length = u32::try_from(14 + header.len() + body).unwrap_or(0);
        data.extend(length.to_be_bytes());
        data.extend([0, 1]);
        data.extend(header);
        data.extend([0xff, 0x93]);
        data.extend(packets.concat());
    }
    data.extend([0xff, 0xd9]);
    data
}

#[cfg(test)]
#[allow(clippy::default_numeric_fallback)]
mod tests {
    use bit_perfect_conformance::j2k::{self, Decoded};
    use bit_perfect_conformance::{jpeg2000, openjpeg};

    use super::*;
    use crate::packet::BlockSize;

    const SQUARE: &[BlockSize] = &[(6, 6)];
    const ALL: &[u8] = &[5, 4, 3, 2, 1, 0];

    fn work(levels: &'static [u8], blocks: &'static [BlockSize]) -> Work {
        Work {
            levels,
            blocks,
            direct_colors: true,
        }
    }

    fn noise(x: usize, y: usize) -> i32 {
        let mut v = (x * 7919 + y * 104_729 + 1) as u64;
        for _ in 0_u32..3 {
            v = (v ^ v >> 15).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
        i32::try_from(v >> 40).unwrap()
    }

    /// An image with 8 bits from the values of each component.
    fn image(
        (width, height): (u32, u32),
        components: usize,
        value: impl Fn(usize, usize, usize) -> i32,
    ) -> Components {
        let plane = |c: usize| {
            (0..height as usize)
                .flat_map(|y| (0..width as usize).map(move |x| (x, y)))
                .map(|(x, y)| value(c, x, y).rem_euclid(256) - 128)
                .collect()
        };
        Components {
            width,
            height,
            bit_depth: 8,
            planes: (0..components).map(plane).collect(),
        }
    }

    /// Smooth on the left, with sharp shapes on the right.
    fn mixed(size: (u32, u32), components: usize) -> Components {
        image(size, components, |c, x, y| {
            if c == 3 {
                // Smooth alpha.
                i32::try_from(x + y).unwrap() / 3
            } else if x < 150 {
                i32::try_from(x + 2 * y + c * 10).unwrap() / 3 + noise(x, y) % 3
            } else {
                i32::from(noise(x / 3, y / 5) % 4 == 0) * 255
            }
        })
    }

    /// Encodes, and checks with three decoders.
    fn check(image: &Components, size: TileSize, work: &Work) -> (usize, Decoded) {
        let data = encode(image, size, work, true);
        assert!(data == encode(image, size, work, false));
        let half = 1 << (image.bit_depth - 1);
        let expected: Vec<Vec<u16>> = image
            .planes
            .iter()
            .map(|p| p.iter().map(|v| u16::try_from(v + half).unwrap()).collect())
            .collect();
        for decode in [openjpeg::decode_codestream, jpeg2000::decode_codestream] {
            let decoded = decode(&data).unwrap();
            assert_eq!((decoded.width, decoded.height), (image.width, image.height));
            assert!(decoded.components == expected);
        }
        let decoded = j2k::decode(&data).unwrap();
        assert!(decoded.components == expected);
        assert_eq!(decoded.header.comments, 0);
        (data.len(), decoded)
    }

    #[test]
    fn the_levels_are_the_best() {
        const EACH: [&[u8]; 6] = [&[0], &[1], &[2], &[3], &[4], &[5]];
        let mut found = Vec::new();
        for image in [
            mixed((140, 90), 1),
            image((90, 130), 1, |_, x, y| noise(x / 9, y / 9) % 2 * 255),
            image((80, 70), 1, noise_component),
        ] {
            let sizes = EACH.map(|levels| check(&image, None, &work(levels, SQUARE)).0);
            let (size, decoded) = check(&image, None, &work(ALL, SQUARE));
            assert_eq!(size, sizes.into_iter().min().unwrap());
            let levels = decoded.tiles[0].styles[0].levels;
            assert_eq!(size, sizes[usize::from(levels)]);
            found.push(levels);
        }
        assert!(
            found.contains(&0) && found.iter().any(|&l| l > 1),
            "{found:?}"
        );
    }

    fn noise_component(c: usize, x: usize, y: usize) -> i32 {
        noise(x + 1000 * c, y)
    }

    #[test]
    fn components_have_their_own_settings() {
        // Smooth alpha on sharp colors.
        let mut image = mixed((300, 100), 4);
        for plane in &mut image.planes {
            *plane = plane
                .chunks(150)
                .skip(1)
                .step_by(2)
                .collect::<Vec<_>>()
                .concat();
        }
        image.width = 150;
        let (size, decoded) = check(&image, None, &work(ALL, &[(6, 6), (5, 5)]));
        let tile = &decoded.tiles[0];
        assert_ne!(tile.styles[0].levels, tile.styles[3].levels);
        if tile.color_transform {
            assert_eq!(tile.styles[0].levels, tile.styles[1].levels);
        }
        for levels in [&[0][..], &[3], &[5]] {
            assert!(size <= check(&image, None, &work(levels, SQUARE)).0);
        }
        // Independent colors, which the transform makes worse.
        let image = super::tests::image((60, 60), 3, noise_component);
        let (_, decoded) = check(&image, None, &work(ALL, SQUARE));
        assert!(!decoded.tiles[0].color_transform);
        // On a tie, the first way: with the transform, and the most levels.
        let flat = super::tests::image((60, 60), 3, |_, _, _| 128);
        let (_, decoded) = check(&flat, None, &work(&[2, 3], SQUARE));
        assert!(decoded.tiles[0].color_transform);
        assert_eq!(decoded.tiles[0].styles[0].levels, 2);
    }

    #[test]
    fn tiles_have_their_own_settings() {
        // More than one group of tiles is coded at a time.
        let image = mixed((300, 200), 4);
        const { assert!(300 * 200 > 2 * PIXELS_AT_ONCE) };
        for (size, count) in [(8, 2), (7, 6), (6, 20)] {
            let (bytes, decoded) = check(&image, Some(size), &work(ALL, &[(6, 6), (4, 5)]));
            assert_eq!(decoded.tiles.len(), count);
            assert_eq!(decoded.header.tile, (1 << size, 1 << size));
            let first = &decoded.tiles[0];
            assert!(decoded.tiles.iter().any(|t| t.styles != first.styles));
            // Choosing for each tile is better than any choice for all.
            for levels in [&[0][..], &[1], &[2], &[3], &[5]] {
                let same = check(&image, Some(size), &work(levels, SQUARE)).0;
                assert!(bytes < same, "{size} {levels:?}: {bytes}, {same}");
            }
        }
    }

    #[test]
    fn sides_near_the_size_of_tiles_and_blocks() {
        for (width, height) in [(63, 65), (64, 64), (65, 1), (2, 129), (127, 66), (5, 3)] {
            let image = mixed((width, height), 3);
            for size in [None, Some(6)] {
                if size.is_some_and(|size| !can_split(width, height, size)) {
                    continue;
                }
                for levels in [&[0][..], &[1], &[5], ALL] {
                    check(
                        &image,
                        size,
                        &work(levels, &[(2, 2), (6, 6), (2, 10), (10, 2)]),
                    );
                }
            }
        }
    }

    #[test]
    fn large_sides_have_several_precincts() {
        for size in [(70_000, 2), (2, 70_000), (32_769, 1), (65_536, 3)] {
            let image = image(size, 1, |_, x, y| noise(x / 3, y / 3) % 3);
            for levels in [&[0][..], &[1], &[2], &[5]] {
                check(&image, None, &work(levels, SQUARE));
            }
        }
    }

    #[test]
    fn the_number_of_tiles_has_a_limit() {
        assert!(!can_split(128, 128, 7));
        assert!(can_split(129, 1, 7));
        assert!(can_split(65_535 * 128, 128, 7));
        assert!(!can_split(65_535 * 128 + 1, 128, 7));
        assert!(!can_split(u32::MAX, u32::MAX, 10));
    }

    #[test]
    fn extreme_samples() {
        for seed in 0..4 {
            let extreme = |c: usize, x: usize, y: usize| match seed {
                0 => noise(x + 99 * c, y) % 2,
                // The signs of the filters, which give the largest values.
                1 => i32::from(x % 2 == y % 2) ^ i32::from(c == 1),
                2 => i32::from(x % 4 < 2) ^ i32::from(c == 1),
                _ => i32::from(x % 8 < 4 && y % 8 < 4) ^ i32::from(c % 2 == 1),
            };
            let mut image = image((70, 66), 3, extreme);
            image.bit_depth = 16;
            for plane in &mut image.planes {
                for value in plane {
                    *value = (*value + 128) * 65_535 - 32_768;
                }
            }
            for levels in [&[1][..], &[3], &[5]] {
                let only_transform = Work {
                    direct_colors: false,
                    ..work(levels, SQUARE)
                };
                check(&image, None, &only_transform);
            }
        }
    }

    #[test]
    fn too_few_guard_bits_are_noticed() {
        let image = image((64, 64), 3, |c, x, y| noise(x + 99 * c, y) % 2 * 255);
        let with = |guard_bits| {
            let depth = Depth {
                bit_depth: 8,
                guard_bits,
            };
            encode_tiles(&image, None, &work(&[5], SQUARE), depth, true).is_ok()
        };
        assert!(!with(1));
        assert!(with(2) && with(7));
    }
}

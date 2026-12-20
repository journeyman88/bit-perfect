// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What each effort and preset do. The measurements are in the design of the
//! encoder.

use bit_perfect_core::primitives::order::Order::{self, Brightness, FirstSeen, Neighbors};
use bit_perfect_core::{Effort, Preset};

use crate::codestream::TileSize;
use crate::packet::BlockSize;
use crate::tile::Work;

/// What to try for an image. Everything is combined with everything.
#[derive(Debug, Clone, Copy)]
pub struct Level {
    pub work: Work,
    pub tiles: &'static [TileSize],
    /// Orders of the colors of a palette chosen by the encoder.
    pub orders: &'static [Order],
}

/// More than 5 wavelet levels save nothing: what is left has a side of a
/// thirty-second.
const ALL_LEVELS: &[u8] = &[5, 4, 3, 2, 1, 0];
const ALL_ORDERS: &[Order] = &[Brightness, FirstSeen, Neighbors];

/// 64×64, the largest blocks.
const SQUARE: &[BlockSize] = &[(6, 6)];
/// Also oblong blocks of the same area.
const OBLONG: &[BlockSize] = &[(6, 6), (5, 7), (7, 5)];

/// Every shape with an area of 64×64 and sides of at least 16.
const ALL_BLOCKS: &[BlockSize] = &[(6, 6), (5, 7), (7, 5), (4, 8), (8, 4)];

const ONE: &[TileSize] = &[None];
const SMALL_TILES: &[TileSize] = &[None, Some(7)];
const ALL_TILES: &[TileSize] = &[None, Some(8), Some(7)];

impl Level {
    pub const fn new(effort: Effort, preset: Preset) -> Self {
        use Preset::{Graphics, Photo, Picture};
        let effort = effort.level();
        let levels: &'static [u8] = match (effort, preset) {
            (0, _) | (1, Photo) => &[5],
            (2..=4, Photo) => &[5, 4, 3],
            (3.., Picture | Graphics) | (5.., _) => ALL_LEVELS,
            (1, Picture | Graphics) | (2.., _) => &[5, 3, 0],
            (1, _) => &[5, 0],
        };
        let direct_colors = match preset {
            Photo => effort >= 1,
            Picture => effort >= 2,
            _ => effort >= 3,
        };
        let tiles = match (effort, preset) {
            (0, _) | (1, Preset::Generic) | (1..=2, Photo) => ONE,
            (..=7, _) => SMALL_TILES,
            _ => ALL_TILES,
        };
        let blocks = match (effort, preset) {
            (9, _) => ALL_BLOCKS,
            (6, Graphics) | (7.., _) => OBLONG,
            _ => SQUARE,
        };
        let orders = match (effort, preset) {
            (0..=4, Photo) => &[],
            (2.., Graphics) | (5.., _) => ALL_ORDERS,
            _ => &[Brightness],
        };
        Self {
            work: Work {
                levels,
                blocks,
                direct_colors,
            },
            tiles,
            orders,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every choice of an effort is also one of the higher efforts of the
    /// same preset, so a higher effort never gives a larger file.
    #[test]
    fn efforts_grow() {
        for preset in [
            Preset::Generic,
            Preset::Photo,
            Preset::Picture,
            Preset::Graphics,
        ] {
            let level = |effort| Level::new(Effort::new(effort).unwrap(), preset);
            for effort in 1..=9 {
                let (low, high) = (level(effort - 1), level(effort));
                let all = |ok: bool| assert!(ok, "{preset:?} at {effort}");
                all(low.work.levels.iter().all(|l| high.work.levels.contains(l)));
                all(low.work.blocks.iter().all(|b| high.work.blocks.contains(b)));
                all(low.tiles.iter().all(|t| high.tiles.contains(t)));
                all(low.orders.iter().all(|o| high.orders.contains(o)));
                all(high.work.direct_colors >= low.work.direct_colors);
            }
        }
    }
}

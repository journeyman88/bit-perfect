// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What each effort and preset try.
//!
//! Every choice here affects the output.

use bit_perfect_core::{Effort, Preset};

use crate::filter::{Filter, Shortest, Strategy};
use crate::form::Order;

/// The candidates to try. The order of the lists decides ties.
#[derive(Debug, Clone, Copy)]
pub struct Level {
    /// The orders of the palettes.
    pub orders: &'static [Order],
    /// The most forms to filter.
    pub forms: usize,
    /// Strategies for palettes and for less than 8 bits per sample.
    pub flat: &'static [Strategy],
    /// Strategies for the other forms.
    pub direct: &'static [Strategy],
    /// The effort of the first compression, when there are more candidates
    /// than `finalists`.
    pub trial: Effort,
    /// How many candidates to compress at the requested effort.
    pub finalists: usize,
}

const NONE: Strategy = Strategy::Fixed(Filter::None);
const SUM: Strategy = Strategy::SmallestSum;
const ENTROPY: Strategy = Strategy::Entropy;
const PAIRS: Strategy = Strategy::Pairs;
/// Best where the pixels are noisy.
const THREE: Strategy = Strategy::Repetitions(Shortest::Three);
/// Best where areas repeat.
const FOUR: Strategy = Strategy::Repetitions(Shortest::Four);

const FAST_TRIAL: Effort = effort(1);
const SLOW_TRIAL: Effort = effort(3);

const fn effort(level: u8) -> Effort {
    match Effort::new(level) {
        Ok(effort) => effort,
        Err(_) => panic!("the effort is out of range"),
    }
}

const FIRST_SEEN: &[Order] = &[Order::FirstSeen];
const BRIGHTNESS: &[Order] = &[Order::Brightness];
const BOTH: &[Order] = &[Order::FirstSeen, Order::Brightness];

impl Level {
    pub fn new(effort: Effort, preset: Preset) -> Self {
        let level = effort.level();
        let direct: &[Strategy] = match (level, preset) {
            (0, _) => &[SUM],
            (1, _) => &[ENTROPY],
            (2..=4, Preset::Photo | Preset::Picture) | (2, Preset::Generic) => &[PAIRS],
            (2..=4, _) => &[NONE, PAIRS],
            (5 | 6, Preset::Photo) => &[THREE],
            (5 | 6, Preset::Picture) => &[FOUR],
            (5 | 6, Preset::Graphics) => &[NONE, FOUR],
            (5 | 6, _) => &[NONE, THREE],
            (7 | 8, Preset::Photo | Preset::Picture) => &[THREE, FOUR],
            (7 | 8, _) => &[NONE, THREE, FOUR],
            (_, Preset::Photo | Preset::Picture) => &[SUM, ENTROPY, PAIRS, THREE, FOUR],
            _ => &[NONE, SUM, ENTROPY, PAIRS, THREE, FOUR],
        };
        // From here on, more palettes and more ways to filter them.
        let thorough = match preset {
            Preset::Graphics => 3,
            Preset::Photo => 8,
            _ => 5,
        };
        let (orders, flat): (_, &[Strategy]) = if level >= 7.max(thorough) {
            (BOTH, &[NONE, SUM, THREE])
        } else if level >= thorough {
            (BOTH, &[NONE, SUM])
        } else if preset == Preset::Photo {
            // Neighboring indices are similar, so filters work.
            (BRIGHTNESS, &[SUM])
        } else {
            (FIRST_SEEN, &[NONE])
        };
        Self {
            orders,
            // Both palettes and the form without one.
            forms: if level >= thorough { 3 } else { 1 },
            flat,
            direct,
            trial: match level {
                0..=8 => FAST_TRIAL,
                _ => SLOW_TRIAL,
            },
            finalists: match level {
                0..=7 => 1,
                8 => 2,
                _ => 3,
            },
        }
    }
}

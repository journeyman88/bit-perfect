// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What each effort and preset try.
//!
//! Every choice here affects the output.

use bit_perfect_core::{Effort, Preset};

use crate::cluster::Clustering;
use crate::image::Work;
use crate::matcher::Search;
use crate::predictor::Prediction;
use crate::shift::Coloring;
use crate::transform::Chain;
use bit_perfect_core::primitives::order::Order;

/// The candidates to try. The order of the lists decides ties.
#[derive(Debug, Clone, Copy)]
pub struct Level {
    /// The orders of the palettes.
    pub orders: &'static [Order],
    /// The predictions for an image of indices.
    pub indexed: &'static [Option<Prediction>],
    /// The transforms without a palette.
    pub direct: &'static [Chain],
    /// Tries them also if the image can have a palette.
    pub direct_too: bool,
    /// The work of the first compression, when there are more candidates than
    /// `finalists`.
    pub trial: Work,
    /// How many candidates to compress with all the work.
    pub finalists: usize,
    pub work: Work,
}

const ALL_MODES: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
/// Left, above, and the two that mix their neighbors best.
const FEW_MODES: &[u8] = &[1, 2, 11, 12];
const SOME_CACHES: &[u32] = &[0, 4, 8, 10];
const ALL_CACHES: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const fn predicted(bits: u32) -> Option<Prediction> {
    Some(Prediction {
        bits,
        modes: ALL_MODES,
    })
}

const NONE: Chain = Chain {
    subtract_green: false,
    prediction: None,
    coloring: None,
};
const GREEN: Chain = Chain {
    subtract_green: true,
    ..NONE
};
const FAST: Chain = Chain {
    prediction: Some(Prediction {
        bits: 5,
        modes: FEW_MODES,
    }),
    ..GREEN
};

/// Prediction after subtracting green.
const fn smooth(bits: u32) -> Chain {
    Chain {
        prediction: predicted(bits),
        ..GREEN
    }
}

/// All the transforms.
const fn colored(bits: u32, color_bits: u32) -> Chain {
    Chain {
        coloring: Some(Coloring {
            bits: color_bits,
            precision: 2,
        }),
        ..smooth(bits)
    }
}

/// Prediction and color transform, which can do the work of subtracting green.
const fn mixed(bits: u32, color_bits: u32) -> Chain {
    Chain {
        subtract_green: false,
        ..colored(bits, color_bits)
    }
}

/// For channels that have nothing in common.
const fn separate(bits: u32) -> Chain {
    Chain {
        prediction: predicted(bits),
        ..NONE
    }
}

const fn search(nearby: usize, depth: u32, nice: usize) -> Search {
    Search {
        nearby,
        depth,
        nice,
    }
}

const fn areas(classes: u32, blocks: usize, sizes: u32) -> Option<Clustering> {
    Some(Clustering {
        classes,
        rounds: 2,
        blocks,
        sizes,
    })
}

const QUICK: Work = Work {
    search: search(4, 4, 32),
    caches: &[0, 8],
    passes: 0,
    areas: None,
    thorough: false,
};

impl Level {
    pub fn new(effort: Effort, preset: Preset) -> Self {
        let level = effort.level();
        let is_photo = matches!(preset, Preset::Photo | Preset::Picture);
        let direct: &[Chain] = match (level, preset) {
            (0, _) => &[FAST],
            (1 | 2, Preset::Graphics) => const { &[NONE, smooth(5)] },
            (1 | 2, _) => const { &[smooth(5)] },
            (3 | 4, Preset::Graphics) => const { &[NONE, GREEN, smooth(4), colored(4, 5)] },
            (3 | 4, Preset::Photo | Preset::Picture) => const { &[smooth(3), colored(3, 5)] },
            (3 | 4, _) => const { &[NONE, smooth(4), colored(4, 5)] },
            (5 | 6, Preset::Photo | Preset::Picture) => {
                const {
                    &[
                        smooth(3),
                        colored(2, 4),
                        colored(3, 4),
                        mixed(2, 4),
                        mixed(3, 4),
                    ]
                }
            }
            (5 | 6, _) => const { &[NONE, GREEN, smooth(3), colored(3, 5), mixed(3, 5)] },
            (7, Preset::Photo | Preset::Picture) => {
                const {
                    &[
                        smooth(3),
                        colored(2, 4),
                        colored(3, 4),
                        mixed(2, 4),
                        mixed(3, 4),
                        separate(3),
                    ]
                }
            }
            (7, _) => {
                const {
                    &[
                        NONE,
                        GREEN,
                        smooth(3),
                        colored(3, 5),
                        mixed(3, 5),
                        separate(3),
                    ]
                }
            }
            _ => {
                const {
                    &[
                        NONE,
                        GREEN,
                        smooth(2),
                        smooth(3),
                        smooth(4),
                        colored(2, 4),
                        colored(3, 4),
                        colored(4, 5),
                        mixed(2, 4),
                        mixed(3, 4),
                        mixed(4, 5),
                        separate(2),
                        separate(3),
                        separate(4),
                    ]
                }
            }
        };
        let orders: &[Order] = match level {
            0..=2 if is_photo => &[Order::Brightness],
            0..=2 => &[Order::FirstSeen],
            3 | 4 => &[Order::FirstSeen, Order::Brightness],
            _ => &[Order::FirstSeen, Order::Brightness, Order::Neighbors],
        };
        let indexed: &[Option<Prediction>] = match level {
            0..=2 => &[None],
            3 | 4 => const { &[None, predicted(4)] },
            5..=7 => const { &[None, predicted(3)] },
            _ => const { &[None, predicted(2), predicted(3), predicted(4)] },
        };
        let work = match level {
            0 => Work {
                search: search(2, 1, 32),
                ..QUICK
            },
            1 => QUICK,
            2 => Work {
                search: search(8, 8, 64),
                caches: SOME_CACHES,
                thorough: true,
                ..QUICK
            },
            3 => Work {
                search: search(8, 8, 64),
                caches: SOME_CACHES,
                passes: 0,
                areas: areas(3, 2000, 1),
                thorough: true,
            },
            4 => Work {
                search: search(16, 16, 128),
                caches: ALL_CACHES,
                passes: 1,
                areas: areas(4, 5000, 1),
                thorough: true,
            },
            5 => Work {
                search: search(16, 32, 256),
                caches: ALL_CACHES,
                passes: 2,
                areas: areas(6, 10_000, 2),
                thorough: true,
            },
            6 => Work {
                search: search(32, 64, 512),
                caches: ALL_CACHES,
                passes: 2,
                areas: areas(6, 20_000, 2),
                thorough: true,
            },
            7 | 8 => Work {
                search: search(32, 64, 512),
                caches: ALL_CACHES,
                passes: 3,
                areas: areas(6, 40_000, 2),
                thorough: true,
            },
            _ => Work {
                search: search(120, 128, 4096),
                caches: ALL_CACHES,
                passes: 4,
                areas: areas(8, 40_000, 3),
                thorough: true,
            },
        };
        Self {
            orders,
            indexed,
            direct,
            direct_too: level >= 3,
            trial: QUICK,
            finalists: match level {
                3 | 4 if preset == Preset::Graphics => 2,
                3..=5 if is_photo => 2,
                0..=5 => 1,
                6..=8 => 2,
                _ => 3,
            },
            work,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_allowed() {
        for effort in 0..=9_u8 {
            for preset in [
                Preset::Generic,
                Preset::Photo,
                Preset::Picture,
                Preset::Graphics,
            ] {
                let level = Level::new(Effort::new(effort).unwrap(), preset);
                assert!(level.finalists > 0);
                assert!(!level.orders.is_empty() && !level.indexed.is_empty());
                let predictions = level.direct.iter().filter_map(|chain| chain.prediction);
                for prediction in predictions.chain(level.indexed.iter().copied().flatten()) {
                    assert!((2..=9).contains(&prediction.bits));
                    assert!(prediction.modes.iter().all(|&mode| mode < 14));
                }
                for coloring in level.direct.iter().filter_map(|chain| chain.coloring) {
                    assert!((2..=9).contains(&coloring.bits) && coloring.precision > 0);
                }
                for work in [level.trial, level.work] {
                    assert!(work.search.nearby <= 120);
                    assert!(work.caches.iter().all(|&bits| bits <= 11));
                    // The groups at the beginning are numbered with 16 bits.
                    assert!(work.areas.is_none_or(|areas| areas.classes <= 8));
                }
            }
        }
    }
}

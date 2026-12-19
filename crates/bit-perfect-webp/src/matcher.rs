// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Search of earlier occurrences of the pixels at a position.
//!
//! The lists of candidates are built once, in order. Then every position can
//! be searched on its own, so fixed ranges are searched in parallel. What is
//! known about the position before only saves time within a range.

use std::ops::Range;

use bit_perfect_core::primitives::parallel;

use crate::nearby::DistanceCodes;
use crate::source::Argb;
use crate::token::MAX_COPY;

/// The longest distance of the format, less the codes for nearby positions.
const MAX_DISTANCE: usize = (1 << 20) - 120;
/// How many positions are searched together.
const RANGE: usize = 1 << 14;
const NONE: u32 = u32::MAX;

/// How much to search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Search {
    /// Nearby positions to try.
    pub nearby: usize,
    /// Candidates of the lists to compare at each position.
    pub depth: u32,
    /// A repetition this long ends the search.
    pub nice: usize,
}

/// A repetition of earlier pixels; none if the length is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Match {
    pub length: u16,
    /// The distance as in the stream.
    pub distance: u32,
}

/// The repetitions found at every position.
#[derive(Debug)]
pub struct Matches {
    /// The longest from a nearby position.
    pub near: Vec<Match>,
    /// The longest from anywhere.
    pub far: Vec<Match>,
}

/// How many pixels from `a` and from `b` are equal, at most `limit`. `a` comes
/// before `b`, and `limit` pixels follow `b`.
#[inline]
fn common_length(pixels: &[Argb], a: usize, b: usize, limit: usize) -> usize {
    let (x, y) = (&pixels[a..], &pixels[b..b + limit]);
    x.iter().zip(y).take_while(|(x, y)| x == y).count()
}

fn limit_at(pixels: &[Argb], position: usize) -> usize {
    (pixels.len() - position).min(MAX_COPY)
}

impl Matches {
    pub fn find(
        pixels: &[Argb],
        codes: &DistanceCodes,
        search: Search,
        single_thread: bool,
    ) -> Self {
        let previous = if search.depth == 0 {
            Vec::new()
        } else {
            lists(pixels)
        };
        let nearest = codes.nearest(search.nearby);
        let ranges: Vec<Range<usize>> = (0..pixels.len())
            .step_by(RANGE)
            .map(|start| start..(start + RANGE).min(pixels.len()))
            .collect();
        let parts = parallel::map(&ranges, single_thread, |range| {
            let near = find_near(pixels, range.clone(), &nearest);
            let far = if search.depth == 0 {
                Vec::new()
            } else {
                find_far(pixels, range.clone(), &previous, &near, codes, search)
            };
            (near, far)
        });
        let mut matches = Self {
            near: Vec::with_capacity(pixels.len()),
            far: Vec::with_capacity(if search.depth == 0 { 0 } else { pixels.len() }),
        };
        for (near, far) in parts {
            matches.near.extend(near);
            matches.far.extend(far);
        }
        matches
    }

    /// The repetitions at a position, each different.
    #[inline]
    pub fn at(&self, position: usize) -> impl Iterator<Item = Match> + use<> {
        let near = self.near[position];
        let far = self.far.get(position).copied().unwrap_or_default();
        let far = if far == near { Match::default() } else { far };
        [near, far].into_iter().filter(|m| m.length > 0)
    }
}

/// For each position, the last one before with the same hash, or [`NONE`].
fn lists(pixels: &[Argb]) -> Vec<u32> {
    let bits = pixels.len().ilog2().clamp(8, 18);
    let mut heads = vec![NONE; 1 << bits];
    let mut previous = vec![NONE; pixels.len()];
    // How many pixels from here on are equal to this one. Inside a flat area
    // every pair is the same, so the hash is of the color and of how much of
    // the area is left.
    let mut runs = vec![1_u16; pixels.len()];
    for i in (0..pixels.len().saturating_sub(1)).rev() {
        if pixels[i] == pixels[i + 1] {
            runs[i] = runs[i + 1].saturating_add(1);
        }
    }
    for (i, (entry, pair)) in (0_u32..).zip(previous.iter_mut().zip(pixels.windows(2))) {
        let run = runs[i as usize];
        let second = if run > 2 { u32::from(run) } else { pair[1] };
        let mixed = pair[0]
            .wrapping_mul(0x9e37_79b1)
            .wrapping_add(second.wrapping_mul(0xc2b2_ae35));
        let hash = (mixed ^ mixed >> 15_u32).wrapping_mul(0x85eb_ca77) >> (32 - bits);
        let head = &mut heads[hash as usize];
        *entry = *head;
        *head = i;
    }
    previous
}

/// Compares every position with each nearby one. Going backwards, the length
/// at a position follows from the one after.
fn find_near(pixels: &[Argb], range: Range<usize>, nearest: &[(u32, u32)]) -> Vec<Match> {
    let mut best = vec![Match::default(); range.len()];
    for &(code, distance) in nearest {
        let d = distance as usize;
        if d >= range.end {
            continue;
        }
        let mut length = if range.end < pixels.len() {
            common_length(
                pixels,
                range.end - d,
                range.end,
                limit_at(pixels, range.end),
            )
        } else {
            0
        };
        let start = range.start.max(d);
        let place = start - range.start..range.len();
        let pairs = pixels[start..range.end]
            .iter()
            .zip(&pixels[start - d..range.end - d]);
        for (best, (a, b)) in best[place].iter_mut().zip(pairs).rev() {
            length = if a == b {
                (length + 1).min(MAX_COPY)
            } else {
                0
            };
            if length > usize::from(best.length) {
                *best = Match {
                    length: u16::try_from(length).expect("at most 4096"),
                    distance: code,
                };
            }
        }
    }
    best
}

fn find_far(
    pixels: &[Argb],
    range: Range<usize>,
    previous: &[u32],
    near: &[Match],
    codes: &DistanceCodes,
    search: Search,
) -> Vec<Match> {
    let mut all = Vec::with_capacity(range.len());
    let (mut length, mut distance) = (0_usize, 0_usize);
    for (position, &near) in range.zip(near) {
        let limit = limit_at(pixels, position);
        // What is left of the repetition at the position before.
        if length > 0 {
            let cut = length == MAX_COPY;
            length -= 1;
            if cut {
                let more = limit - length;
                let after = position + length;
                length += common_length(pixels, after - distance, after, more);
            }
        }
        if length < 2 {
            length = 0;
        }
        let known = usize::from(near.length);
        if length.max(known) < search.nice.min(limit) {
            // Shorter than a nearby one is of no use.
            let mut best = length.max(known).max(1);
            let mut candidate = previous[position];
            for _ in 0..search.depth {
                #[cfg(test)]
                steps::add();
                let start = candidate as usize;
                if candidate == NONE || position - start > MAX_DISTANCE || best >= limit {
                    break;
                }
                if pixels[start + best] == pixels[position + best] {
                    let found = common_length(pixels, start, position, limit);
                    if found > best {
                        (best, length, distance) = (found, found, position - start);
                        if found >= search.nice {
                            break;
                        }
                    }
                }
                candidate = previous[start];
            }
        }
        all.push(if length > known {
            Match {
                length: u16::try_from(length).expect("at most 4096"),
                distance: codes.code(u32::try_from(distance).expect("within the window")),
            }
        } else {
            Match::default()
        });
    }
    all
}

/// How many candidates the tests make this thread compare.
#[cfg(test)]
mod steps {
    use std::cell::Cell;

    thread_local! {
        static STEPS: Cell<u64> = const { Cell::new(0) };
    }

    pub fn add() {
        STEPS.set(STEPS.get() + 1);
    }

    pub fn take() -> u64 {
        STEPS.replace(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Noise;

    const ALL: Search = Search {
        nearby: 120,
        depth: 10000,
        nice: MAX_COPY,
    };

    fn sample(count: u32, colors: u32) -> Vec<Argb> {
        let mut state = 7_u32;
        (0..count)
            .map(|i| {
                state = state.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
                if i % 700 > 600 {
                    9
                } else {
                    (state >> 24_u32) % colors
                }
            })
            .collect()
    }

    fn distance(code: u32, width: u32) -> usize {
        if code > 120 {
            code as usize - 120
        } else {
            bit_perfect_conformance::vp8l::nearby(code as usize, width as usize)
        }
    }

    #[test]
    fn repetitions_are_real_and_as_long_as_possible() {
        let pixels = sample(20_000, 3);
        let codes = DistanceCodes::new(50);
        let matches = Matches::find(&pixels, &codes, ALL, false);
        assert!(matches.far.iter().any(|m| m.length > 4));
        for i in 0..pixels.len() {
            for found in matches.at(i) {
                let (length, d) = (usize::from(found.length), distance(found.distance, 50));
                assert_eq!(common_length(&pixels, i - d, i, length), length);
                let end = i + length;
                assert!(
                    end == pixels.len() || length == MAX_COPY || pixels[end] != pixels[end - d]
                );
            }
        }
    }

    #[test]
    fn long_areas_and_the_edge_of_the_window() {
        let flat = vec![5; 3 * RANGE];
        let matches = Matches::find(&flat, &DistanceCodes::new(64), ALL, false);
        assert_eq!(matches.at(0).count(), 0);
        assert_eq!(usize::from(matches.near[1].length), MAX_COPY);

        for (gap, found) in [(MAX_DISTANCE, true), (MAX_DISTANCE + 1, false)] {
            let mut pixels: Vec<Argb> = (0..u32::try_from(gap).unwrap() + 4).collect();
            for i in 0..4 {
                pixels[gap + i] = pixels[i];
            }
            let matches = Matches::find(&pixels, &DistanceCodes::new(1000), ALL, false);
            let expected = if found {
                Match {
                    length: 4,
                    distance: 1 << 20,
                }
            } else {
                Match::default()
            };
            assert_eq!(matches.far[gap], expected);
        }
    }

    #[test]
    fn search_steps_are_limited() {
        const COUNT: usize = 100_000;
        let mut noise = Noise(9);
        let mut runs = Vec::new();
        while runs.len() < COUNT {
            let color = noise.below(2);
            let length = noise.below(40) as usize + 1;
            runs.extend(std::iter::repeat_n(color, length));
        }
        runs.truncate(COUNT);
        let mut periodic: Vec<Argb> = (0..130).cycle().take(COUNT).collect();
        for pixel in periodic.iter_mut().step_by(3001) {
            *pixel = noise.color();
        }
        let bits = (0..COUNT).map(|_| noise.below(2)).collect();
        for (name, pixels) in [("runs", runs), ("periodic", periodic), ("bits", bits)] {
            for depth in [0, 1, 16, 128] {
                let search = Search {
                    nearby: 8,
                    depth,
                    nice: 256,
                };
                steps::take();
                Matches::find(&pixels, &DistanceCodes::new(100), search, true);
                let steps = steps::take();
                assert_eq!(steps > 0, depth > 0, "{name}");
                assert!(steps <= COUNT as u64 * u64::from(depth), "{name}");
            }
        }
    }
}

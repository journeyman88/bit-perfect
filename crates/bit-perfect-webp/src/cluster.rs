// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Division of an image into areas with different codes.

use bit_perfect_core::primitives::cost;
use bit_perfect_core::primitives::parallel;

use crate::histogram::Alphabets;
use crate::token::Token;

/// How much to look for the best areas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clustering {
    /// Classes for each of green, red and blue at the beginning.
    pub classes: u32,
    /// How many times each block is assigned again, before and after joining.
    pub rounds: u32,
    /// The most blocks: the smallest size that gives no more is tried first.
    pub blocks: usize,
    /// How many sizes to try.
    pub sizes: u32,
}

impl Clustering {
    /// The sizes of the blocks to try, as powers of 2.
    pub fn sizes(&self, (width, height): (usize, usize)) -> Vec<u32> {
        let count = |bits: u32| width.div_ceil(1 << bits) * height.div_ceil(1 << bits);
        let first = (3..9).find(|&bits| count(bits) <= self.blocks).unwrap_or(9);
        (first..=9)
            .take(self.sizes as usize)
            .filter(|&bits| count(bits) > 1)
            .collect()
    }
}

/// The codes used by each block of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Areas {
    /// A block is a square with a side of 2^`bits`. With only one group the
    /// blocks have no effect.
    pub bits: u32,
    /// Blocks in a row.
    pub columns: usize,
    /// The group of each block.
    pub groups: Vec<u16>,
    /// The symbols of each group.
    pub histograms: Vec<Vec<u32>>,
}

/// The symbols of a block, sorted, with how many times each occurs.
type Block = Vec<(u16, u32)>;

impl Areas {
    /// The same codes everywhere.
    pub fn single(histogram: Vec<u32>) -> Self {
        Self {
            bits: 16,
            columns: 1,
            groups: vec![0],
            histograms: vec![histogram],
        }
    }

    #[inline]
    pub fn group_at(&self, x: usize, y: usize) -> usize {
        usize::from(self.groups[(y >> self.bits) * self.columns + (x >> self.bits)])
    }

    /// The groups that seem to need the least space, with blocks of this size.
    pub fn new(
        tokens: &[Token],
        (width, height): (usize, usize),
        bits: u32,
        alphabets: Alphabets,
        effort: &Clustering,
        single_thread: bool,
    ) -> Self {
        let columns = width.div_ceil(1 << bits);
        let rows = height.div_ceil(1 << bits);
        let blocks = blocks(
            tokens,
            width,
            (columns, rows),
            bits,
            alphabets,
            single_thread,
        );
        let length = alphabets.len();

        let (mut groups, mut count) = classes(&blocks, alphabets, effort.classes);
        let mut histograms = sums(&blocks, &groups, count, length);
        for _ in 0..effort.rounds {
            groups = assign(&blocks, &histograms, alphabets, single_thread);
            (groups, count) = renumber(&groups);
            histograms = sums(&blocks, &groups, count, length);
        }
        join(&mut groups, histograms, alphabets, single_thread);
        (groups, count) = renumber(&groups);
        histograms = sums(&blocks, &groups, count, length);
        for _ in 0..effort.rounds.max(1) {
            if histograms.len() == 1 {
                break;
            }
            groups = assign(&blocks, &histograms, alphabets, single_thread);
            (groups, count) = renumber(&groups);
            histograms = sums(&blocks, &groups, count, length);
        }
        Self {
            bits,
            columns,
            groups,
            histograms,
        }
    }
}

/// The symbols of the tokens that start in each block.
fn blocks(
    tokens: &[Token],
    width: usize,
    (columns, rows): (usize, usize),
    bits: u32,
    alphabets: Alphabets,
    single_thread: bool,
) -> Vec<Block> {
    let mut symbols: Vec<Vec<u16>> = vec![Vec::new(); columns * rows];
    let (mut x, mut y) = (0_usize, 0_usize);
    for &token in tokens {
        let block = &mut symbols[(y >> bits) * columns + (x >> bits)];
        alphabets.symbols(token, |symbol| {
            block.push(u16::try_from(symbol).expect("a few thousand symbols"));
        });
        x += token.span();
        if x >= width {
            y += x / width;
            x %= width;
        }
    }
    let length = alphabets.len();
    parallel::map(&symbols, single_thread, |symbols| {
        if symbols.len() > length / 16 {
            // Counting is faster than sorting.
            let mut counts = vec![0_u32; length];
            for &symbol in symbols {
                counts[usize::from(symbol)] += 1;
            }
            let all = (0_u16..).zip(counts);
            return all.filter(|&(_, count)| count > 0).collect();
        }
        let mut symbols = symbols.clone();
        symbols.sort_unstable();
        symbols
            .chunk_by(|a, b| a == b)
            .map(|same| {
                (
                    same[0],
                    u32::try_from(same.len()).expect("a block is small"),
                )
            })
            .collect()
    })
}

/// Puts together the blocks whose green, red and blue need similar space.
fn classes(blocks: &[Block], alphabets: Alphabets, levels: u32) -> (Vec<u16>, usize) {
    let bounds = [0, alphabets.red(), alphabets.blue(), alphabets.alpha()];
    let sizes: Vec<[u64; 3]> = blocks
        .iter()
        .map(|block| {
            let mut counts: [Vec<u32>; 3] = Default::default();
            for &(symbol, count) in block {
                let symbol = usize::from(symbol);
                if let Some(part) = (0..3).find(|&i| symbol < bounds[i + 1]) {
                    counts[part].push(count);
                }
            }
            counts.map(|counts| cost::entropy(&counts))
        })
        .collect();
    let levels = u64::from(levels);
    let mut class = vec![0_u16; blocks.len()];
    for part in 0..3 {
        let values = || sizes.iter().map(|sizes| sizes[part]);
        let min = values().min().unwrap_or_default();
        let span = values().max().unwrap_or_default() - min + 1;
        for (class, value) in class.iter_mut().zip(values()) {
            let level = u16::try_from((value - min) * levels / span).expect("a few levels");
            *class = *class * u16::try_from(levels).expect("a few levels") + level;
        }
    }
    renumber(&class)
}

/// Numbers the groups in the order of their first appearance, and counts them.
fn renumber(groups: &[u16]) -> (Vec<u16>, usize) {
    let largest = groups.iter().max().map_or(0, |&g| usize::from(g));
    let mut numbers = vec![u16::MAX; largest + 1];
    let mut count = 0_u16;
    let renumbered = groups
        .iter()
        .map(|&group| {
            let number = &mut numbers[usize::from(group)];
            if *number == u16::MAX {
                *number = count;
                count += 1;
            }
            *number
        })
        .collect();
    (renumbered, usize::from(count))
}

fn sums(blocks: &[Block], groups: &[u16], count: usize, length: usize) -> Vec<Vec<u32>> {
    let mut histograms = vec![vec![0_u32; length]; count];
    for (block, &group) in blocks.iter().zip(groups) {
        let histogram = &mut histograms[usize::from(group)];
        for &(symbol, count) in block {
            histogram[usize::from(symbol)] += count;
        }
    }
    histograms
}

/// The group whose codes are best for each block. On a tie, the first.
fn assign(
    blocks: &[Block],
    histograms: &[Vec<u32>],
    alphabets: Alphabets,
    single_thread: bool,
) -> Vec<u16> {
    let costs = parallel::map(histograms, single_thread, |histogram| {
        let parts = alphabets.split(histogram).map(|part| {
            let total = cost::log2(part.iter().sum::<u32>().max(1));
            let costs = part.iter().map(|&f| match f {
                // Dear, because the code would have to be longer.
                0 => total + (3 << cost::LOG2_FRACTION_BITS),
                f => total - cost::log2(f),
            });
            costs.collect::<Vec<u32>>()
        });
        parts.concat()
    });
    // The costs of a symbol in all the groups are next to each other, so that
    // the groups are compared together.
    let count = costs.len();
    let mut table = vec![0_u32; count * alphabets.len()];
    for (group, costs) in costs.iter().enumerate() {
        for (place, &cost) in table[group..].iter_mut().step_by(count).zip(costs) {
            *place = cost;
        }
    }
    parallel::map(blocks, single_thread, |block| {
        let mut sizes = vec![0_u64; count];
        for &(symbol, times) in block {
            let costs = &table[usize::from(symbol) * count..][..count];
            for (size, &cost) in sizes.iter_mut().zip(costs) {
                *size += u64::from(times) * u64::from(cost);
            }
        }
        let best = (0_u16..).zip(sizes).min_by_key(|&(_, size)| size);
        best.expect("there is a group").0
    })
}

/// Joins two groups at a time while it saves space, the best first.
fn join(
    groups: &mut [u16],
    mut histograms: Vec<Vec<u32>>,
    alphabets: Alphabets,
    single_thread: bool,
) {
    let mut sizes: Vec<u64> = histograms.iter().map(|h| alphabets.size(h)).collect();
    // What joining each group to each one before saves.
    let saved = |sizes: &[u64], histograms: &[Vec<u32>], a: usize, b: usize| {
        let mut buffer = Vec::new();
        let joined = alphabets.joined_size(&histograms[a], &histograms[b], &mut buffer);
        (sizes[a] + sizes[b]).saturating_sub(joined)
    };
    let numbers: Vec<usize> = (0..histograms.len()).collect();
    let mut savings: Vec<Vec<u64>> = parallel::map(&numbers, single_thread, |&b| {
        (0..b).map(|a| saved(&sizes, &histograms, a, b)).collect()
    });
    let mut target: Vec<usize> = numbers.clone();
    loop {
        let mut best = (0_u64, 0_usize, 0_usize);
        for (b, row) in savings.iter().enumerate() {
            for (a, &saving) in row.iter().enumerate() {
                if saving > best.0 {
                    best = (saving, a, b);
                }
            }
        }
        let (saving, a, b) = best;
        if saving == 0 {
            break;
        }
        let removed = std::mem::take(&mut histograms[b]);
        for (total, count) in histograms[a].iter_mut().zip(&removed) {
            *total += count;
        }
        sizes[a] = alphabets.size(&histograms[a]);
        target[b] = a;
        savings[b].fill(0);
        for row in &mut savings[b + 1..] {
            row[b] = 0;
        }
        let updated = parallel::map(&numbers, single_thread, |&other| {
            if other == a || histograms[other].is_empty() {
                0
            } else {
                saved(&sizes, &histograms, a.min(other), a.max(other))
            }
        });
        for (other, saving) in updated.into_iter().enumerate() {
            if other < a {
                savings[a][other] = saving;
            } else if other > a {
                savings[other][a] = saving;
            }
        }
    }
    for group in groups {
        let mut last = usize::from(*group);
        while target[last] != last {
            last = target[last];
        }
        *group = u16::try_from(last).expect("as many as before");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::OPAQUE;
    use crate::testing::Noise;

    const EFFORT: Clustering = Clustering {
        classes: 4,
        rounds: 2,
        blocks: 1000,
        sizes: 2,
    };

    #[test]
    fn sizes_of_the_blocks() {
        assert_eq!(EFFORT.sizes((1, 1)), []);
        assert_eq!(EFFORT.sizes((8, 8)), []);
        assert_eq!(EFFORT.sizes((9, 8)), [3]);
        assert_eq!(EFFORT.sizes((100, 100)), [3, 4]);
        assert_eq!(EFFORT.sizes((1000, 1000)), [6, 7]);
        assert_eq!(EFFORT.sizes((16384, 16384)), [9]);
    }

    /// The histogram of a group that has only literals with these greens.
    fn greens(values: &[usize]) -> Vec<u32> {
        let alphabets = Alphabets::new(0);
        let mut histogram = vec![0; alphabets.len()];
        for &value in values {
            histogram[value] = 5000;
            histogram[alphabets.red()] += 5000;
            histogram[alphabets.blue()] += 5000;
            histogram[alphabets.alpha() + 255] += 5000;
        }
        histogram
    }

    #[test]
    fn equal_groups_are_joined_into_the_first() {
        let (a, b) = (greens(&[1, 2, 3, 4]), greens(&[101, 102, 103, 104]));
        let all = vec![a.clone(), b.clone(), b, a.clone(), a];
        let mut groups = vec![0, 1, 2, 3, 4, 2, 0];
        join(&mut groups, all, Alphabets::new(0), false);
        assert_eq!(groups, [0, 1, 1, 0, 0, 1, 0]);
    }

    #[test]
    fn a_block_that_suits_two_groups_takes_the_first() {
        let groups = [greens(&[9, 8]), greens(&[1, 2]), greens(&[1, 2])];
        let block = vec![(1, 4), (2, 4)];
        assert_eq!(assign(&[block], &groups, Alphabets::new(0), false), [1]);
    }

    #[test]
    fn threads_do_not_change_the_groups() {
        let mut noise = Noise(6);
        let tokens: Vec<Token> = (0..200 * 200_u32)
            .map(|i| {
                let limit = 1 << ((i / 200 / 40 + i % 200 / 50) % 8 + 1);
                Token::Literal(OPAQUE | noise.below(limit) << 8_u32 | noise.below(7))
            })
            .collect();
        let areas = |single_thread| {
            Areas::new(
                &tokens,
                (200, 200),
                3,
                Alphabets::new(0),
                &EFFORT,
                single_thread,
            )
        };
        let one = areas(true);
        assert!(one.histograms.len() > 2);
        assert_eq!(one, areas(false));
    }
}

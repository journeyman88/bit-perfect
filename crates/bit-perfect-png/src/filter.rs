// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Row filters, and the strategies that choose one for each row.

use bit_perfect_core::primitives::{cost, parallel};

use bit_perfect_core::primitives::pixels::groups;

/// The filter of a row. The numbers are those of the format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    None = 0,
    Sub = 1,
    Up = 2,
    Average = 3,
    Paeth = 4,
}

const FILTERS: [Filter; 5] = [
    Filter::None,
    Filter::Sub,
    Filter::Up,
    Filter::Average,
    Filter::Paeth,
];

/// How to choose the filter of each row. On a tie, the first filter wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    /// The same for every row.
    Fixed(Filter),
    /// The smallest sum of the absolute values of the bytes, as signed.
    SmallestSum,
    /// The smallest estimated size of the bytes.
    Entropy,
    /// The fewest distinct pairs of neighboring bytes.
    Pairs,
    /// The smallest estimated size after replacing the repetitions, of at
    /// least so many bytes, of the bytes already chosen.
    Repetitions(Shortest),
}

/// The shortest repetition that counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortest {
    Three,
    Four,
}

/// The unfiltered rows of an image, packed as the format requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rows {
    pub data: Vec<u8>,
    /// Bytes in a row, at least 1.
    pub length: usize,
    /// Distance between a byte and the one that filters compare it with, in
    /// the pixel to the left.
    pub pixel: usize,
}

impl Rows {
    /// A row and the one above it, which is empty for the first.
    fn at(&self, y: usize) -> (&[u8], &[u8]) {
        let start = y * self.length;
        let above = match y {
            0 => &[],
            _ => &self.data[start - self.length..start],
        };
        (&self.data[start..start + self.length], above)
    }

    fn count(&self) -> usize {
        self.data.len() / self.length
    }

    /// For each strategy, the filter of each row.
    pub fn choose(&self, strategies: &[Strategy], single_thread: bool) -> Vec<Vec<Filter>> {
        let groups = groups(self.count(), self.length);
        let parts = parallel::map(&groups, single_thread, |group| {
            let mut scorer = Scorer::new(strategies);
            let mut filtered = FILTERS.map(|_| vec![0_u8; self.length]);
            let mut chosen = vec![Vec::with_capacity(group.len()); strategies.len()];
            let mut histories: Vec<History> = strategies.iter().map(|&s| History::new(s)).collect();
            for y in group.clone() {
                let (row, above) = self.at(y);
                if scorer.is_needed {
                    for (filter, output) in FILTERS.into_iter().zip(&mut filtered) {
                        apply(filter, self.pixel, row, above, output);
                    }
                }
                for ((chosen, &strategy), history) in
                    chosen.iter_mut().zip(strategies).zip(&mut histories)
                {
                    let best = scorer.best(strategy, &filtered, history);
                    history.add(&filtered[best as usize]);
                    chosen.push(best);
                }
            }
            chosen
        });
        (0..strategies.len())
            .map(|i| {
                parts
                    .iter()
                    .flat_map(|part| part[i].iter().copied())
                    .collect()
            })
            .collect()
    }

    /// The content to compress: each row after the number of its filter.
    pub fn filtered(&self, filters: &[Filter], single_thread: bool) -> Vec<u8> {
        let parts = parallel::map(&groups(self.count(), self.length), single_thread, |group| {
            let mut output = vec![0_u8; group.len() * (self.length + 1)];
            for (y, output) in group.clone().zip(output.chunks_exact_mut(self.length + 1)) {
                let (row, above) = self.at(y);
                output[0] = filters[y] as u8;
                apply(filters[y], self.pixel, row, above, &mut output[1..]);
            }
            output
        });
        parts.concat()
    }
}

/// Filters `row`. `above` is empty for the first row, which is as if it were
/// all zeros; `output` is as long as `row`.
fn apply(filter: Filter, pixel: usize, row: &[u8], above: &[u8], output: &mut [u8]) {
    let is_first = above.is_empty();
    match filter {
        Filter::None => output.copy_from_slice(row),
        Filter::Up if is_first => output.copy_from_slice(row),
        // Above and above to the left there are zeros, so the nearest to the
        // prediction is always the byte to the left.
        Filter::Paeth if is_first => apply(Filter::Sub, pixel, row, above, output),
        _ => {
            // In the first pixel the bytes to the left are zeros.
            let edge = pixel.min(row.len());
            let (first, rest) = output.split_at_mut(edge);
            let (first_row, current) = row.split_at(edge);
            let left = &row[..current.len()];
            match filter {
                Filter::None => {}
                Filter::Sub => {
                    first.copy_from_slice(first_row);
                    for ((out, &x), &a) in rest.iter_mut().zip(current).zip(left) {
                        *out = x.wrapping_sub(a);
                    }
                }
                Filter::Up => {
                    for ((out, &x), &b) in output.iter_mut().zip(row).zip(above) {
                        *out = x.wrapping_sub(b);
                    }
                }
                Filter::Average if is_first => {
                    first.copy_from_slice(first_row);
                    for ((out, &x), &a) in rest.iter_mut().zip(current).zip(left) {
                        *out = x.wrapping_sub(a >> 1_u32);
                    }
                }
                Filter::Average => {
                    for ((out, &x), &b) in first.iter_mut().zip(first_row).zip(above) {
                        *out = x.wrapping_sub(b >> 1_u32);
                    }
                    let up = &above[edge..];
                    for (((out, &x), &a), &b) in rest.iter_mut().zip(current).zip(left).zip(up) {
                        // Half the sum, rounded down, without overflow.
                        *out = x.wrapping_sub((a & b) + ((a ^ b) >> 1_u32));
                    }
                }
                Filter::Paeth => {
                    // The nearest is always the byte above.
                    for ((out, &x), &b) in first.iter_mut().zip(first_row).zip(above) {
                        *out = x.wrapping_sub(b);
                    }
                    let up = &above[edge..];
                    for ((((out, &x), &a), &b), &c) in
                        rest.iter_mut().zip(current).zip(left).zip(up).zip(above)
                    {
                        *out = x.wrapping_sub(paeth(a, b, c));
                    }
                }
            }
        }
    }
}

/// Which of left, above and above to the left is nearest to left + above -
/// above to the left. On a tie, the first.
#[inline]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (wide_a, wide_b, wide_c) = (i16::from(a), i16::from(b), i16::from(c));
    let to_a = (wide_b - wide_c).abs();
    let to_b = (wide_a - wide_c).abs();
    let to_c = (wide_a + wide_b - 2 * wide_c).abs();
    let b_or_c = if to_b <= to_c { b } else { c };
    if to_a <= to_b && to_a <= to_c {
        a
    } else {
        b_or_c
    }
}

/// Gives filtered rows a score, with the memory this needs.
struct Scorer {
    /// False if every strategy is fixed.
    is_needed: bool,
    /// For each pair of bytes, the last row that had it; empty if no strategy
    /// counts pairs.
    seen: Vec<u32>,
    row: u32,
}

impl Scorer {
    fn new(strategies: &[Strategy]) -> Self {
        let pairs = if strategies.contains(&Strategy::Pairs) {
            1 << 16_u32
        } else {
            0
        };
        Self {
            is_needed: strategies.iter().any(|s| !matches!(s, Strategy::Fixed(_))),
            seen: vec![0; pairs],
            row: 0,
        }
    }

    fn best(
        &mut self,
        strategy: Strategy,
        filtered: &[Vec<u8>; 5],
        history: &mut History,
    ) -> Filter {
        if let Strategy::Fixed(filter) = strategy {
            return filter;
        }
        let mut best = (u64::MAX, Filter::None);
        for (filter, row) in FILTERS.into_iter().zip(filtered) {
            let score = match strategy {
                Strategy::Fixed(_) => 0,
                Strategy::SmallestSum => sum(row),
                Strategy::Entropy => entropy(row),
                Strategy::Pairs => self.pairs(row),
                Strategy::Repetitions(_) => history.size(row),
            };
            if score < best.0 {
                best = (score, filter);
            }
        }
        best.1
    }

    fn pairs(&mut self, row: &[u8]) -> u64 {
        // A group has at most 2^18 rows, so this does not overflow.
        self.row += 1;
        let mut count = 0_u64;
        for (&first, &second) in row.iter().zip(&row[1..]) {
            let seen = &mut self.seen[usize::from(u16::from_le_bytes([first, second]))];
            count += u64::from(*seen != self.row);
            *seen = self.row;
        }
        count
    }
}

/// The longest distance of DEFLATE.
const WINDOW: u32 = 32768;
/// The longest repetition of DEFLATE.
const MAX_LENGTH: usize = 258;
const HASH_BITS: u32 = 16;
/// Only the beginning of longer rows is examined, so that positions fit in 32
/// bits.
const MAX_EXAMINED: usize = 1 << 24_u32;

/// The rows chosen by one strategy, to find repetitions.
struct History {
    /// 3 or 4, or 0 if the strategy does not look for repetitions.
    shortest: usize,
    /// The last rows, and the one being examined.
    bytes: Vec<u8>,
    /// For each hash, 1 + the last position that had it.
    last: Vec<u32>,
    /// The entries of `last` replaced by the row being examined.
    replaced: Vec<(usize, u32)>,
}

impl History {
    fn new(strategy: Strategy) -> Self {
        let shortest = match strategy {
            Strategy::Repetitions(Shortest::Three) => 3,
            Strategy::Repetitions(Shortest::Four) => 4,
            _ => 0,
        };
        Self {
            shortest,
            bytes: Vec::new(),
            last: vec![0; if shortest == 0 { 0 } else { 1 << HASH_BITS }],
            replaced: Vec::new(),
        }
    }

    /// Adds `position` and returns the previous one with the same hash.
    #[inline]
    fn insert(&mut self, position: usize) -> Option<usize> {
        let bytes = self.bytes[position..].first_chunk::<4>()?;
        let word = u32::from_le_bytes(*bytes) << if self.shortest == 3 { 8_u32 } else { 0 };
        let hash = (word.wrapping_mul(0x9e37_79b1) >> (u32::BITS - HASH_BITS)) as usize;
        let next = u32::try_from(position + 1).expect("the bytes are limited");
        let previous = std::mem::replace(&mut self.last[hash], next);
        self.replaced.push((hash, previous));
        // Zero means that there is none.
        let is_near = previous != 0 && next - previous < WINDOW;
        is_near.then(|| previous as usize - 1)
    }

    /// Estimates the size of `row` if it came next.
    fn size(&mut self, row: &[u8]) -> u64 {
        let start = self.bytes.len();
        self.bytes
            .extend_from_slice(&row[..row.len().min(MAX_EXAMINED)]);
        let mut literals = [0_u32; 256];
        let mut bits = 0_u64;
        // Where the last repetition ends.
        let mut covered = start;
        for position in start..self.bytes.len() {
            let previous = self.insert(position);
            if position < covered {
                continue;
            }
            let length = previous.map_or(0, |previous| {
                let (old, new) = (&self.bytes[previous..], &self.bytes[position..]);
                let pairs = old.iter().zip(new).take(MAX_LENGTH);
                pairs.take_while(|(a, b)| a == b).count()
            });
            match previous {
                Some(previous) if length >= self.shortest => {
                    // Counting the length too gives worse choices.
                    bits += u64::from((position - previous).ilog2());
                    covered = position + length;
                }
                _ => literals[usize::from(self.bytes[position])] += 1,
            }
        }
        while let Some((hash, previous)) = self.replaced.pop() {
            self.last[hash] = previous;
        }
        self.bytes.truncate(start);
        cost::entropy(&literals) + (bits << cost::LOG2_FRACTION_BITS)
    }

    /// Adds the row that was chosen.
    fn add(&mut self, row: &[u8]) {
        if self.shortest == 0 {
            return;
        }
        let start = self.bytes.len();
        self.bytes
            .extend_from_slice(&row[..row.len().min(MAX_EXAMINED)]);
        for position in start..self.bytes.len() {
            self.insert(position);
        }
        self.replaced.clear();
    }
}

fn sum(row: &[u8]) -> u64 {
    // The sum of a part is below 2^32.
    row.chunks(1 << 16_u32)
        .map(|part| {
            let sum: u32 = part
                .iter()
                .map(|&v| u32::from(v.min(v.wrapping_neg())))
                .sum();
            u64::from(sum)
        })
        .sum()
}

fn entropy(row: &[u8]) -> u64 {
    // The limit matters only for rows of gigabytes, whose counts would not
    // fit in 32 bits.
    let row = &row[..row.len().min(1 << 31_u32)];
    // Equal neighbors would make one counter wait for itself.
    let mut counts = [[0_u32; 256]; 2];
    let (pairs, rest) = row.as_chunks::<2>();
    for &[a, b] in pairs {
        counts[0][usize::from(a)] += 1;
        counts[1][usize::from(b)] += 1;
    }
    for &a in rest {
        counts[0][usize::from(a)] += 1;
    }
    let [mut first, second] = counts;
    for (a, b) in first.iter_mut().zip(second) {
        *a += b;
    }
    cost::entropy(&first)
}

#[cfg(test)]
#[allow(clippy::default_numeric_fallback)]
mod tests {
    use super::*;

    /// The definition in the specification, byte by byte.
    fn unfilter(filtered: &[u8], length: usize, pixel: usize) -> Vec<u8> {
        let mut rows: Vec<Vec<u8>> = vec![vec![0; length]];
        for line in filtered.chunks_exact(length + 1) {
            let above = rows.last().unwrap();
            let mut row: Vec<u8> = Vec::new();
            for x in 0..length {
                let left = |r: &[u8]| {
                    if x < pixel {
                        0
                    } else {
                        i32::from(r[x - pixel])
                    }
                };
                let (a, b, c) = (left(&row), i32::from(above[x]), left(above));
                let predicted = match line[0] {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => (a + b) / 2,
                    4 => {
                        let p = a + b - c;
                        let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                        if pa <= pb && pa <= pc {
                            a
                        } else if pb <= pc {
                            b
                        } else {
                            c
                        }
                    }
                    other => panic!("filter {other}"),
                };
                let value = (i32::from(line[1 + x]) + predicted) % 256;
                row.push(u8::try_from(value).unwrap());
            }
            rows.push(row);
        }
        rows[1..].concat()
    }

    /// Ramps with noise, so that the filters differ and wrap around.
    fn rows(length: usize, count: usize, pixel: usize) -> Rows {
        let mut state = 1_u32;
        let data = (0..length * count)
            .map(|i| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = state.to_be_bytes()[0] >> (i / length % 8);
                let ramp = (i % length * 3 + i / length * 7) % 256;
                u8::try_from(ramp).unwrap().wrapping_add(noise)
            })
            .collect();
        Rows {
            data,
            length,
            pixel,
        }
    }

    const ADAPTIVE: [Strategy; 5] = [
        Strategy::SmallestSum,
        Strategy::Entropy,
        Strategy::Pairs,
        Strategy::Repetitions(Shortest::Three),
        Strategy::Repetitions(Shortest::Four),
    ];

    #[test]
    fn filters_can_be_undone() {
        for pixel in [1, 2, 3, 4, 6, 8] {
            // The shortest is a row of one pixel.
            for length in [pixel, 2 * pixel, 37 * pixel] {
                let rows = rows(length, 12, pixel);
                let strategies: Vec<Strategy> = FILTERS
                    .map(Strategy::Fixed)
                    .into_iter()
                    .chain(ADAPTIVE)
                    .collect();
                for (strategy, filters) in strategies.iter().zip(rows.choose(&strategies, true)) {
                    let filtered = rows.filtered(&filters, true);
                    assert_eq!(filtered.len(), (length + 1) * 12);
                    let undone = unfilter(&filtered, length, pixel);
                    assert_eq!(undone, rows.data, "{strategy:?}, {pixel}, {length}");
                }
            }
        }
    }

    /// The rows fill several groups. The strategies that look at one row alone
    /// must give what they give without groups.
    #[test]
    fn groups_do_not_change_the_choices() {
        let rows = rows(3000, 400, 3);
        assert!(groups(rows.count(), rows.length).len() > 3);
        let together = rows.choose(&ADAPTIVE, false);
        assert_eq!(together, rows.choose(&ADAPTIVE, true));
        for (filters, strategy) in together.iter().zip(ADAPTIVE) {
            assert!(filters.iter().any(|f| *f != filters[0]), "{strategy:?}");
            assert_eq!(rows.choose(&[strategy], true)[0], *filters);
            assert_eq!(rows.filtered(filters, true), rows.filtered(filters, false));
            if matches!(strategy, Strategy::Repetitions(_)) {
                continue;
            }
            let mut scorer = Scorer::new(&ADAPTIVE);
            let mut history = History::new(strategy);
            let mut outputs = FILTERS.map(|_| vec![0; rows.length]);
            for (y, chosen) in filters.iter().enumerate() {
                let (row, above) = rows.at(y);
                for (filter, output) in FILTERS.into_iter().zip(&mut outputs) {
                    apply(filter, rows.pixel, row, above, output);
                }
                let best = scorer.best(strategy, &outputs, &mut history);
                assert_eq!(*chosen, best, "{strategy:?}, row {y}");
            }
        }
    }

    #[test]
    fn repetitions_make_rows_smaller() {
        for shortest in [Shortest::Three, Shortest::Four] {
            let mut history = History::new(Strategy::Repetitions(shortest));
            let row: Vec<u8> = (0..200).collect();
            let alone = history.size(&row);
            assert_eq!(alone, entropy(&row), "{shortest:?}");
            assert_eq!(history.size(&row), alone, "a row left something behind");
            history.add(&row);
            // One repetition at distance 200.
            let repeated = u64::from(200_u32.ilog2()) << cost::LOG2_FRACTION_BITS;
            assert_eq!(history.size(&row), repeated, "{shortest:?}");
            let other: Vec<u8> = row.iter().rev().copied().collect();
            assert_eq!(history.size(&other), alone, "{shortest:?}");
        }
    }

    #[test]
    fn scores() {
        assert_eq!(sum(&[0, 1, 255, 128, 127]), 1 + 1 + 128 + 127);
        assert_eq!(entropy(&[7; 100]), 0);
        assert_eq!(entropy(&[1, 2, 1, 2]), 4 << cost::LOG2_FRACTION_BITS);
        let mut scorer = Scorer::new(&ADAPTIVE);
        assert_eq!(scorer.pairs(&[1, 2, 1, 2, 1]), 2);
        assert_eq!(scorer.pairs(&[1, 2, 1, 2, 2]), 3);
        assert_eq!(scorer.pairs(&[5]), 0);
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The reversible 5/3 wavelet (annex F).

use std::ops::Range;

use bit_perfect_core::primitives::parallel;

/// A rectangle of coefficients. The position matters: the coefficients at
/// even coordinates become the low frequencies.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub x0: u32,
    pub y0: u32,
    pub width: usize,
    pub height: usize,
    pub data: Vec<i32>,
}

impl Plane {
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    fn row(&self, row: usize) -> &[i32] {
        &self.data[row * self.width..][..self.width]
    }
}

/// How many even positions there are among `count` from `start`.
fn even(start: u32, count: usize) -> usize {
    (count + usize::from(start.is_multiple_of(2))) / 2
}

/// Rows that one thread transforms at once.
const ROWS: usize = 32;

/// Divides a plane into the four bands LL, HL, LH and HH. The standard
/// transforms the columns before the rows.
pub fn analyze(plane: &Plane, single_thread: bool) -> [Plane; 4] {
    let (low_width, low_height) = (even(plane.x0, plane.width), even(plane.y0, plane.height));
    let (high_width, high_height) = (plane.width - low_width, plane.height - low_height);
    let band = |width, height, dx: u32, dy: u32| Plane {
        x0: (plane.x0 + 1 - dx) / 2,
        y0: (plane.y0 + 1 - dy) / 2,
        width,
        height,
        data: Vec::with_capacity(width * height),
    };
    let mut bands = [
        band(low_width, low_height, 0, 0),
        band(high_width, low_height, 1, 0),
        band(low_width, high_height, 0, 1),
        band(high_width, high_height, 1, 1),
    ];
    if plane.is_empty() {
        return bands;
    }
    let groups: Vec<Range<usize>> = (0..plane.height)
        .step_by(ROWS)
        .map(|start| start..plane.height.min(start + ROWS))
        .collect();
    let parts = parallel::map(
        &groups,
        single_thread || plane.data.len() < 1 << 14_u32,
        |rows| analyze_rows(plane, rows.clone()),
    );
    for part in parts {
        for (band, part) in bands.iter_mut().zip(part) {
            band.data.extend(part);
        }
    }
    bands
}

/// The coefficients of the four bands that come from some rows.
fn analyze_rows(plane: &Plane, rows: Range<usize>) -> [Vec<i32>; 4] {
    let odd = |row: usize| !plane.y0.is_multiple_of(2) ^ !row.is_multiple_of(2);
    let last = plane.height - 1;
    // The image is extended by reflection.
    let near = |row: usize| {
        let before = if row == 0 { 1 } else { row - 1 };
        let after = if row == last { last - 1 } else { row + 1 };
        (before, after)
    };
    let high = |row: usize| -> Vec<i32> {
        if last == 0 {
            return plane.row(0).iter().map(|v| v * 2_i32).collect();
        }
        let (before, after) = near(row);
        let sides = plane.row(before).iter().zip(plane.row(after));
        let row = plane.row(row).iter().zip(sides);
        row.map(|(v, (a, b))| v - ((a + b) >> 1_u32)).collect()
    };

    let capacity = |part: usize| part / 4 + plane.width;
    let size = rows.len() * plane.width;
    let mut bands = [(); 4].map(|()| Vec::with_capacity(capacity(size)));
    // The last row of high frequencies, which two rows of low ones need.
    let mut known: Option<(usize, Vec<i32>)> = None;
    for row in rows {
        let (mut line, vertical) = if odd(row) {
            let line = match known.take() {
                Some((r, line)) if r == row => line,
                _ => high(row),
            };
            known = Some((row, line.clone()));
            (line, 2)
        } else if last == 0 {
            (plane.row(0).to_vec(), 0)
        } else {
            let (before, after) = near(row);
            let above = match known.take() {
                Some((r, line)) if r == before => line,
                _ => high(before),
            };
            let below = high(after);
            let sides = above.iter().zip(&below);
            let values = plane.row(row).iter().zip(sides);
            let line = values
                .map(|(v, (a, b))| v + ((a + b + 2_i32) >> 2_u32))
                .collect();
            known = Some((after, below));
            (line, 0)
        };
        analyze_line(&mut line, !plane.x0.is_multiple_of(2));
        let first_low = usize::from(!plane.x0.is_multiple_of(2));
        bands[vertical].extend(line.iter().skip(first_low).step_by(2));
        bands[vertical + 1].extend(line.iter().skip(1 - first_low).step_by(2));
    }
    bands
}

/// Transforms a line in place. `odd` tells if its first position is odd.
fn analyze_line(line: &mut [i32], odd: bool) {
    let last = line.len() - 1;
    if last == 0 {
        if odd {
            line[0] *= 2_i32;
        }
        return;
    }
    lift(line, usize::from(!odd), |v, sides| v - (sides >> 1_u32));
    lift(line, usize::from(odd), |v, sides| {
        v + ((sides + 2_i32) >> 2_u32)
    });
}

/// Changes every second item, given the sum of the two beside it.
fn lift(line: &mut [i32], first: usize, f: impl Fn(i32, i32) -> i32) {
    let last = line.len() - 1;
    if first == 0 {
        line[0] = f(line[0], 2_i32 * line[1]);
    }
    for i in ((2 - first)..last).step_by(2) {
        line[i] = f(line[i], line[i - 1] + line[i + 1]);
    }
    if last % 2 == first {
        line[last] = f(line[last], 2_i32 * line[last - 1]);
    }
}

#[cfg(test)]
#[allow(clippy::default_numeric_fallback)]
mod tests {
    use super::*;

    /// Equations F-5 and F-6 on a line whose first position is `start`.
    fn undo(line: &mut [i32], start: u32) {
        let odd = |i: usize| !(start as usize + i).is_multiple_of(2);
        if line.len() == 1 {
            line[0] /= if odd(0) { 2 } else { 1 };
            return;
        }
        let last = line.len() - 1;
        for (step, high) in [(0, false), (1, true)] {
            for i in (0..=last).filter(|&i| odd(i) == high) {
                let before = line[if i == 0 { 1 } else { i - 1 }];
                let after = line[if i == last { last - 1 } else { i + 1 }];
                if step == 0 {
                    line[i] -= (before + after + 2) >> 2;
                } else {
                    line[i] += (before + after) >> 1;
                }
            }
        }
    }

    fn synthesize(bands: &[Plane; 4], x0: u32, y0: u32, width: usize, height: usize) -> Vec<i32> {
        let odd = |start: u32, i: usize| (start as usize + i) % 2;
        let mut sources = [0, 1, 2, 3].map(|i: usize| bands[i].data.iter());
        let mut data = Vec::new();
        for y in 0..height {
            let mut row: Vec<i32> = (0..width)
                .map(|x| *sources[2 * odd(y0, y) + odd(x0, x)].next().unwrap())
                .collect();
            undo(&mut row, x0);
            data.extend(row);
        }
        for x in 0..width {
            let mut column: Vec<i32> = data.iter().skip(x).step_by(width).copied().collect();
            undo(&mut column, y0);
            for (y, value) in column.into_iter().enumerate() {
                data[y * width + x] = value;
            }
        }
        assert!(sources.iter_mut().all(|s| s.next().is_none()));
        data
    }

    #[test]
    fn every_size_and_position_is_undone() {
        let mut random = 3_u32;
        for (width, height) in [1, 2, 3, 4, 5, 8, 70]
            .into_iter()
            .flat_map(|w| [1, 2, 3, 4, 5, 31, 32, 33, 64, 65].map(|h| (w, h)))
        {
            for (x0, y0) in [(0, 0), (1, 0), (0, 1), (7, 9)] {
                let data: Vec<i32> = (0..width * height)
                    .map(|_| {
                        random = random.wrapping_mul(0x915f_77f5).wrapping_add(0x3c6e_f35f);
                        // Often the extremes of 17 bits.
                        match random >> 29 {
                            0..3 => 65_535,
                            3..6 => -65_535,
                            _ => i32::try_from(random >> 15 & 0xffff).unwrap() - 32_768,
                        }
                    })
                    .collect();
                let plane = Plane {
                    x0,
                    y0,
                    width,
                    height,
                    data,
                };
                let bands = analyze(&plane, true);
                assert_eq!(bands, analyze(&plane, false));
                for band in &bands {
                    assert_eq!(band.data.len(), band.width * band.height);
                }
                assert_eq!((bands[3].x0, bands[3].y0), (x0 / 2, y0 / 2));
                assert_eq!((bands[0].x0, bands[0].y0), (x0.div_ceil(2), y0.div_ceil(2)));
                let restored = synthesize(&bands, x0, y0, width, height);
                assert!(restored == plane.data, "{width}×{height} at {x0},{y0}");
            }
        }
    }
}

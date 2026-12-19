// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Short codes for the distances of nearby positions.

/// How many distances have a code of their own.
pub const NEARBY: usize = 120;

/// The codes for images of one width.
#[derive(Debug)]
pub struct DistanceCodes {
    /// The distances of the first codes, in order.
    distances: Vec<u32>,
    /// The lowest code of each short distance, or 0.
    codes: Vec<u8>,
}

impl DistanceCodes {
    pub fn new(width: u32) -> Self {
        // The specification lists the positions from the nearest. On a tie,
        // the column nearest to this one; then the one to the left.
        let mut positions: Vec<(u32, u32, bool, u32)> = Vec::new();
        for rows in 0..=7_u32 {
            for columns in 0..=8_u32 {
                let squared = rows * rows + columns * columns;
                if squared > 0 {
                    positions.push((squared, columns, false, rows));
                }
                if rows > 0 && (1..=7).contains(&columns) {
                    positions.push((squared, columns, true, rows));
                }
            }
        }
        positions.sort_unstable();
        debug_assert_eq!(positions.len(), NEARBY);
        let distances: Vec<u32> = positions
            .iter()
            .map(|&(_, columns, to_the_right, rows)| {
                if to_the_right {
                    (rows * width).saturating_sub(columns).max(1)
                } else {
                    rows * width + columns
                }
            })
            .collect();
        let mut codes = vec![0_u8; 7 * width as usize + 9];
        for (code, &distance) in (1_u8..).zip(&distances) {
            let slot = &mut codes[distance as usize];
            if *slot == 0 {
                *slot = code;
            }
        }
        Self { distances, codes }
    }

    /// The code of a distance from 1.
    #[inline]
    pub fn code(&self, distance: u32) -> u32 {
        match self.codes.get(distance as usize) {
            Some(&code) if code > 0 => u32::from(code),
            _ => distance + 120,
        }
    }

    /// The distances of the first `count` codes, without repetitions.
    pub fn nearest(&self, count: usize) -> Vec<(u32, u32)> {
        (1_u32..)
            .zip(&self.distances[..count])
            .map(|(code, &distance)| (code, distance))
            .filter(|&(code, distance)| self.code(distance) == code)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bit_perfect_conformance::vp8l;

    #[test]
    fn decoders_get_the_same_distances() {
        for width in [1, 2, 3, 7, 8, 9, 15, 16, 17, 100, 16384] {
            let codes = DistanceCodes::new(width);
            for distance in 1..8 * width + 20 {
                let code = codes.code(distance);
                let decoded = if code <= 120 {
                    vp8l::nearby(code as usize, width as usize)
                } else {
                    code as usize - 120
                };
                assert_eq!(decoded, distance as usize, "width {width}");
            }
            for (code, distance) in codes.nearest(NEARBY) {
                let decoded = vp8l::nearby(code as usize, width as usize);
                assert_eq!(decoded, distance as usize);
            }
        }
        assert_eq!(DistanceCodes::new(100).nearest(NEARBY).len(), NEARBY);
    }
}

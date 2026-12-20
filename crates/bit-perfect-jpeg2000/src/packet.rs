// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Bands divided into blocks, and the packets that contain them (annex B).

use std::ops::Range;

use bit_perfect_core::primitives::parallel;

use crate::coder::{self, Block, Orientation};
use crate::wavelet::Plane;

/// Logarithms of the width and height of the code blocks: from 2 to 10, with
/// a sum of at most 12.
pub type BlockSize = (u8, u8);

/// The largest precincts have a side of 2^15 samples.
const PRECINCT: u8 = 15;

/// A coded band.
pub struct Band {
    /// The most planes that a block may have.
    pub max_planes: u8,
    /// Blocks in the two directions, in the grid that starts at coordinate 0.
    columns: Range<u32>,
    rows: Range<u32>,
    /// In rows.
    blocks: Vec<Block>,
}

/// The cells of `size` (a logarithm) that `count` samples from `start` touch.
fn cells(start: u32, count: usize, size: u8) -> Range<u32> {
    if count == 0 {
        return 0..0;
    }
    let last = u32::try_from(start as usize + count - 1).expect("inside the image");
    start >> size..(last >> size) + 1
}

/// Codes every block of a band.
pub fn code_band(
    plane: &Plane,
    orientation: Orientation,
    max_planes: u8,
    size: BlockSize,
    single_thread: bool,
) -> Band {
    let mut columns = cells(plane.x0, plane.width, size.0);
    let mut rows = cells(plane.y0, plane.height, size.1);
    if plane.is_empty() {
        (columns, rows) = (0..0, 0..0);
    }
    // The part of a block inside the band.
    let part = |cell: u32, size: u8, start: u32, count: usize| {
        let from = ((cell as usize) << size).max(start as usize);
        let to = ((cell as usize + 1) << size).min(start as usize + count);
        from - start as usize..to - start as usize
    };
    let places: Vec<(u32, u32)> = rows
        .clone()
        .flat_map(|y| columns.clone().map(move |x| (x, y)))
        .collect();
    let blocks = parallel::map(&places, single_thread, |&(x, y)| {
        let x = part(x, size.0, plane.x0, plane.width);
        let y = part(y, size.1, plane.y0, plane.height);
        coder::encode(
            &plane.data[y.start * plane.width + x.start..],
            plane.width,
            (x.len(), y.len()),
            orientation,
        )
    });
    Band {
        max_planes,
        columns,
        rows,
        blocks,
    }
}

impl Band {
    /// True if a block has more planes than the main header will declare.
    pub fn overflows(&self) -> bool {
        self.blocks.iter().any(|b| b.planes > self.max_planes)
    }
}

/// The packets of one resolution: the low frequencies alone, or three bands of
/// details. `plane` has the position and size of the resolution; there is
/// a packet for each precinct, usually one.
pub fn packets(bands: &[Band], plane: (u32, u32, usize, usize), size: BlockSize) -> Vec<u8> {
    let (x0, y0, width, height) = plane;
    let mut data = Vec::new();
    if width == 0 || height == 0 {
        return data;
    }
    // Bands of details have half the side of their resolution.
    let cell = if bands.len() == 1 {
        PRECINCT
    } else {
        PRECINCT - 1
    };
    for y in cells(y0, height, PRECINCT) {
        for x in cells(x0, width, PRECINCT) {
            let inside = |precinct: u32, size: u8, all: &Range<u32>| {
                let scale = cell - size;
                let start = (precinct << scale).max(all.start);
                start..((precinct + 1) << scale).min(all.end).max(start)
            };
            let parts: Vec<(Range<u32>, Range<u32>)> = bands
                .iter()
                .map(|band| {
                    (
                        inside(x, size.0, &band.columns),
                        inside(y, size.1, &band.rows),
                    )
                })
                .collect();
            packet(bands, &parts, &mut data);
        }
    }
    data
}

fn packet(bands: &[Band], parts: &[(Range<u32>, Range<u32>)], data: &mut Vec<u8>) {
    let parts: Vec<(&Band, usize, Vec<&Block>)> = bands
        .iter()
        .zip(parts)
        .map(|(band, (columns, rows))| {
            let width = band.columns.len();
            let blocks = rows
                .clone()
                .flat_map(|y| columns.clone().map(move |x| (x, y)))
                .map(|(x, y)| {
                    let row = (y - band.rows.start) as usize;
                    &band.blocks[row * width + (x - band.columns.start) as usize]
                })
                .collect();
            (band, columns.len(), blocks)
        })
        .collect();
    let mut header = HeaderWriter::new();
    let has_data = |block: &&&Block| block.planes > 0;
    let filled = || {
        parts
            .iter()
            .flat_map(|(_, _, blocks)| blocks)
            .filter(has_data)
    };
    if filled().next().is_none() {
        header.write(0, 1);
        data.extend(header.finish());
        return;
    }
    header.write(1, 1);
    for (band, width, blocks) in &parts {
        // 0 for the blocks that are in this packet, the only one.
        let included = blocks.iter().map(|b| u32::from(b.planes == 0));
        let mut inclusion = TagTree::new(included.collect(), *width);
        let missing = blocks.iter().map(|b| match b.planes {
            // It does not affect the others.
            0 => u32::MAX,
            planes => u32::from(band.max_planes - planes),
        });
        let mut missing = TagTree::new(missing.collect(), *width);
        for (i, block) in blocks.iter().enumerate() {
            let at = (i % width, i / width);
            inclusion.write(&mut header, at, 1);
            if block.planes == 0 {
                continue;
            }
            missing.write(&mut header, at, u32::MAX);
            let passes = 3 * u32::from(block.planes) - 2;
            write_passes(&mut header, passes);
            // The length has at least this many bits, and can have more.
            let length = u32::try_from(block.data.len()).expect("blocks are small");
            let usual = 3 + passes.ilog2();
            let needed = u32::BITS - length.leading_zeros();
            let more = needed.saturating_sub(usual);
            for _ in 0..more {
                header.write(1, 1);
            }
            header.write(0, 1);
            header.write(length, usual + more);
        }
    }
    data.extend(header.finish());
    for block in filled() {
        data.extend(&block.data);
    }
}

/// Table B.4.
fn write_passes(header: &mut HeaderWriter, passes: u32) {
    match passes {
        1 => header.write(0, 1),
        2 => header.write(0b10, 2),
        3..=5 => header.write(0b1100 + passes - 3, 4),
        6..=36 => header.write((0b1111 << 5) + passes - 6, 9),
        _ => header.write((0b1_1111_1111 << 7) + passes - 37, 16),
    }
}

/// Writes bits from the most significant. After a byte 0xFF, the next has
/// only seven.
struct HeaderWriter {
    bytes: Vec<u8>,
    current: u32,
    left: u32,
}

impl HeaderWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            current: 0,
            left: 8,
        }
    }

    fn write(&mut self, value: u32, count: u32) {
        for i in (0..count).rev() {
            self.left -= 1;
            self.current |= (value >> i & 1) << self.left;
            if self.left == 0 {
                self.push();
            }
        }
    }

    fn push(&mut self) {
        let byte = self.current.to_le_bytes()[0];
        self.bytes.push(byte);
        self.current = 0;
        self.left = if byte == 0xff { 7 } else { 8 };
    }

    /// The last byte is never 0xFF.
    fn finish(mut self) -> Vec<u8> {
        let empty = if self.bytes.last() == Some(&0xff) {
            7
        } else {
            8
        };
        if self.left < empty || empty == 7 {
            self.push();
        }
        self.bytes
    }
}

/// A tag tree (B.10.2): each node has the least value of up to four below.
struct TagTree {
    /// From the leaves to the root: the width, and the nodes.
    levels: Vec<(usize, Vec<Node>)>,
}

#[derive(Clone, Copy)]
struct Node {
    value: u32,
    /// The reader knows that the value is not less than this.
    known: u32,
    /// The reader knows the value.
    done: bool,
}

impl TagTree {
    fn new(values: Vec<u32>, width: usize) -> Self {
        let node = |value| Node {
            value,
            known: 0,
            done: false,
        };
        let mut levels = vec![(width, values.into_iter().map(node).collect::<Vec<_>>())];
        while let Some((width, below)) = levels.last()
            && below.len() > 1
        {
            let above_width = width.div_ceil(2);
            let height = (below.len() / width).div_ceil(2);
            let mut above = vec![node(u32::MAX); above_width * height];
            for (i, child) in below.iter().enumerate() {
                let parent = &mut above[i / width / 2 * above_width + i % width / 2];
                parent.value = parent.value.min(child.value);
            }
            levels.push((above_width, above));
        }
        Self { levels }
    }

    /// Writes what the reader needs to know if the value of a leaf is less than
    /// `limit` and, if so, which it is.
    fn write(&mut self, header: &mut HeaderWriter, (x, y): (usize, usize), limit: u32) {
        let mut least = 0;
        for (level, (width, nodes)) in self.levels.iter_mut().enumerate().rev() {
            let node = &mut nodes[(y >> level) * *width + (x >> level)];
            node.known = node.known.max(least);
            while !node.done && node.known < limit {
                if node.known == node.value {
                    header.write(1, 1);
                    node.done = true;
                } else {
                    header.write(0, 1);
                    node.known += 1;
                }
            }
            least = node.known;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_are_stuffed() {
        let written = |bits: &[(u32, u32)]| {
            let mut header = HeaderWriter::new();
            for &(value, count) in bits {
                header.write(value, count);
            }
            header.finish()
        };
        assert_eq!(written(&[(0, 1)]), [0]);
        assert_eq!(written(&[(0x1234, 16)]), [0x12, 0x34]);
        assert_eq!(written(&[(0xff, 8)]), [0xff, 0]);
        assert_eq!(written(&[(0x1ff, 9)]), [0xff, 0x40]);
        // Seven bits complete the byte after 0xFF.
        assert_eq!(written(&[(0x7fff, 15)]), [0xff, 0x7f]);
    }

    #[test]
    fn tag_trees() {
        // The example of B.10.2, of which the standard gives the first bits.
        let values = vec![1, 3, 2, 3, 2, 3, 2, 2, 1, 4, 3, 2, 2, 2, 2, 2, 1, 2];
        let mut tree = TagTree::new(values, 6);
        let mut header = HeaderWriter::new();
        tree.write(&mut header, (0, 0), u32::MAX);
        tree.write(&mut header, (1, 0), u32::MAX);
        // 01111 and 001, with zeros at the end.
        assert_eq!(header.finish(), [0b0111_1001]);
    }

    #[test]
    fn cells_of_a_grid() {
        assert_eq!(cells(0, 64, 6), 0..1);
        assert_eq!(cells(0, 65, 6), 0..2);
        assert_eq!(cells(63, 2, 6), 0..2);
        assert_eq!(cells(64, 1, 6), 1..2);
        assert_eq!(cells(5, 0, 6), 0..0);
    }
}

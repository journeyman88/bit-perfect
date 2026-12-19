// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The container: signature, chunks and their checksums.

use bit_perfect_core::{EncodeError, PayloadColor, PayloadLayout};

/// The most data bytes in a chunk: 2^31 - 1.
pub const MAX_CHUNK_LENGTH: u32 = u32::MAX >> 1_u32;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

/// Length, type and checksum of a chunk.
const CHUNK_OVERHEAD: u64 = 12;

/// `CRC[k][b]` is the CRC-32 of the byte `b` followed by `k` zeros.
static CRC: [[u32; 256]; 8] = crc_tables();

const fn crc_tables() -> [[u32; 256]; 8] {
    let mut tables = [[0_u32; 256]; 8];
    let mut byte = 0_u32;
    while byte < 256 {
        let mut crc = byte;
        let mut bit = 0_u32;
        while bit < 8 {
            crc = (crc >> 1_u32) ^ (0xedb8_8320 * (crc & 1));
            bit += 1;
        }
        tables[0][byte as usize] = crc;
        byte += 1;
    }
    let mut k = 1_usize;
    while k < 8 {
        let mut i = 0_usize;
        while i < 256 {
            let previous = tables[k - 1][i];
            tables[k][i] = (previous >> 8_u32) ^ tables[0][(previous & 0xff) as usize];
            i += 1;
        }
        k += 1;
    }
    tables
}

/// Adds `data` to a checksum in progress, which starts from `u32::MAX` and
/// must be inverted at the end.
fn update_crc(mut crc: u32, data: &[u8]) -> u32 {
    let (blocks, rest) = data.as_chunks::<8>();
    for &[a, b, c, d, e, f, g, h] in blocks {
        let [a, b, c, d] = (crc ^ u32::from_le_bytes([a, b, c, d])).to_le_bytes();
        crc = CRC[7][usize::from(a)]
            ^ CRC[6][usize::from(b)]
            ^ CRC[5][usize::from(c)]
            ^ CRC[4][usize::from(d)]
            ^ CRC[3][usize::from(e)]
            ^ CRC[2][usize::from(f)]
            ^ CRC[1][usize::from(g)]
            ^ CRC[0][usize::from(h)];
    }
    for &byte in rest {
        let [low, ..] = crc.to_le_bytes();
        crc = (crc >> 8_u32) ^ CRC[0][usize::from(low ^ byte)];
    }
    crc
}

/// A PNG file being written, one chunk after the other.
pub struct ChunkWriter {
    bytes: Vec<u8>,
}

impl ChunkWriter {
    /// Starts a file whose chunks have about `capacity` bytes.
    pub fn new(capacity: usize) -> Self {
        let mut bytes = Vec::with_capacity(capacity.saturating_add(SIGNATURE.len()));
        bytes.extend(SIGNATURE);
        Self { bytes }
    }

    /// # Errors
    ///
    /// [`EncodeError::OutputTooLarge`] if a chunk cannot hold `data`.
    pub fn chunk(&mut self, name: [u8; 4], data: &[u8]) -> Result<(), EncodeError> {
        let length = u32::try_from(data.len())
            .ok()
            .filter(|&length| length <= MAX_CHUNK_LENGTH)
            .ok_or(EncodeError::OutputTooLarge)?;
        self.bytes.extend(length.to_be_bytes());
        self.bytes.extend(name);
        self.bytes.extend_from_slice(data);
        let crc = !update_crc(update_crc(u32::MAX, &name), data);
        self.bytes.extend(crc.to_be_bytes());
        Ok(())
    }

    /// `IHDR`.
    pub fn header(&mut self, layout: &PayloadLayout) -> Result<(), EncodeError> {
        let mut data = Vec::with_capacity(13);
        data.extend(layout.width.to_be_bytes());
        data.extend(layout.height.to_be_bytes());
        let color_type: u8 = match layout.color {
            PayloadColor::Gray { .. } => 0,
            PayloadColor::Rgb { .. } => 2,
            PayloadColor::Indexed { .. } => 3,
            PayloadColor::GrayAlpha => 4,
            PayloadColor::Rgba => 6,
        };
        // The last three: the only compression, the only filter method, not
        // interlaced.
        data.extend([layout.bit_depth, color_type, 0, 0, 0]);
        self.chunk(*b"IHDR", &data)
    }

    /// `PLTE` and `tRNS`, if the image has them.
    pub fn colors(&mut self, color: &PayloadColor) -> Result<(), EncodeError> {
        if let PayloadColor::Indexed { palette } = color {
            let rgb: Vec<u8> = palette.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect();
            self.chunk(*b"PLTE", &rgb)?;
        }
        let transparency = transparency(color);
        if !transparency.is_empty() {
            self.chunk(*b"tRNS", &transparency)?;
        }
        Ok(())
    }

    /// The image data, in `IDAT` chunks of at most `max_length` bytes.
    pub fn image_data(&mut self, payload: &[u8], max_length: u32) -> Result<(), EncodeError> {
        // Where a u32 does not fit, no slice is longer than a usize.
        let length = usize::try_from(max_length).unwrap_or(usize::MAX);
        payload
            .chunks(length)
            .try_for_each(|part| self.chunk(*b"IDAT", part))
    }

    /// Writes `IEND` and returns the file.
    pub fn finish(mut self) -> Result<Vec<u8>, EncodeError> {
        self.chunk(*b"IEND", &[])?;
        Ok(self.bytes)
    }
}

/// The content of `tRNS`, empty if it is not needed.
fn transparency(color: &PayloadColor) -> Vec<u8> {
    match color {
        PayloadColor::Gray { transparent } => {
            transparent.iter().flat_map(|v| v.to_be_bytes()).collect()
        }
        PayloadColor::Rgb { transparent } => transparent
            .iter()
            .flatten()
            .flat_map(|v| v.to_be_bytes())
            .collect(),
        PayloadColor::Indexed { palette } => {
            // The colors after the last alpha are opaque.
            let count = palette
                .iter()
                .rposition(|color| color[3] != u8::MAX)
                .map_or(0, |last| last + 1);
            palette[..count].iter().map(|color| color[3]).collect()
        }
        PayloadColor::GrayAlpha | PayloadColor::Rgba => Vec::new(),
    }
}

/// How many bytes [`ChunkWriter::colors`] adds to a file.
pub fn colors_size(color: &PayloadColor) -> u64 {
    let palette = match color {
        PayloadColor::Indexed { palette } => CHUNK_OVERHEAD + 3 * palette.len() as u64,
        _ => 0,
    };
    match transparency(color).len() as u64 {
        0 => palette,
        length => palette + CHUNK_OVERHEAD + length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc(data: &[u8]) -> u32 {
        !update_crc(u32::MAX, data)
    }

    #[test]
    fn crc_of_known_values() {
        assert_eq!(crc(b""), 0);
        assert_eq!(crc(b"IEND"), 0xae42_6082);
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        assert_eq!(
            crc(b"The quick brown fox jumps over the lazy dog"),
            0x414f_a339
        );
    }

    #[test]
    fn crc_does_not_depend_on_the_parts() {
        let data: Vec<u8> = (0_u8..200).collect();
        for split in 0..data.len() {
            let (first, second) = data.split_at(split);
            let parts = !update_crc(update_crc(u32::MAX, first), second);
            assert_eq!(parts, crc(&data), "split at {split}");
        }
    }

    #[test]
    fn image_data_is_split_at_the_limit() {
        let payload: Vec<u8> = (0_u8..25).collect();
        for (limit, expected) in [
            (10, vec![10, 10, 5]),
            (5, vec![5; 5]),
            (25, vec![25]),
            (MAX_CHUNK_LENGTH, vec![25]),
        ] {
            let mut writer = ChunkWriter::new(0);
            writer.image_data(&payload, limit).unwrap();
            let mut rest = &writer.finish().unwrap()[SIGNATURE.len()..];
            let mut lengths = Vec::new();
            let mut joined = Vec::new();
            while let [a, b, c, d, tail @ ..] = rest {
                let length = usize::try_from(u32::from_be_bytes([*a, *b, *c, *d])).unwrap();
                if tail.starts_with(b"IDAT") {
                    lengths.push(length);
                    joined.extend_from_slice(&tail[4..4 + length]);
                }
                rest = &tail[4 + length + 4..];
            }
            assert_eq!(lengths, expected, "limit {limit}");
            assert_eq!(joined, payload, "limit {limit}");
        }
    }

    #[test]
    fn size_of_the_color_chunks() {
        for color in [
            PayloadColor::Gray { transparent: None },
            PayloadColor::Gray {
                transparent: Some(3),
            },
            PayloadColor::Rgb {
                transparent: Some([1, 2, 3]),
            },
            PayloadColor::Rgba,
            PayloadColor::Indexed {
                palette: vec![[1, 2, 3, 255]; 5],
            },
            PayloadColor::Indexed {
                palette: vec![[1, 2, 3, 255], [4, 5, 6, 0], [7, 8, 9, 255]],
            },
        ] {
            let mut writer = ChunkWriter::new(0);
            writer.colors(&color).unwrap();
            let written = (writer.bytes.len() - SIGNATURE.len()) as u64;
            assert_eq!(colors_size(&color), written, "{color:?}");
        }
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What the unit tests share.

use bit_perfect_conformance::vp8l::{self, Decoded};
use bit_perfect_core::primitives::bits::{BitWriter, Bits};

use crate::image::{Work, main_image};
use crate::source::{Argb, OPAQUE};
use crate::transform::Transformed;

/// Numbers that look random.
pub struct Noise(pub u32);

impl Noise {
    /// Below `limit`, which is at most 2^16.
    pub fn below(&mut self, limit: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
        ((self.0 >> 16_u32) * limit) >> 16_u32
    }

    pub fn color(&mut self) -> Argb {
        self.below(1 << 16) << 16_u32 | self.below(1 << 16)
    }
}

/// Smooth areas, noise and repetitions, all with some transparency.
pub fn mixed(width: u32, height: u32) -> Vec<Argb> {
    let mut noise = Noise(width * 31 + height);
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let color = match (x / 7 + y / 5) % 3 {
                0 => noise.color(),
                1 => {
                    OPAQUE
                        | ((x * 3 + y) % 256) << 16_u32
                        | ((x + y * 2) % 256) << 8_u32
                        | (x % 256)
                }
                _ => 0x80ff_0000 | (x % 3),
            };
            pixels.push(color);
        }
    }
    pixels
}

/// Writes a payload and reads it with a decoder that follows the RFC.
pub fn decode(transformed: &Transformed, width: u32, height: u32, work: &Work) -> Decoded {
    let body = main_image(&transformed.pixels, transformed.width, work, false);
    decode_parts(&transformed.header, &body, width, height)
}

pub fn decode_parts(header: &Bits, body: &Bits, width: u32, height: u32) -> Decoded {
    let mut writer = BitWriter::new();
    writer.write(0x2f, 8);
    writer.write(width - 1, 14);
    writer.write(height - 1, 14);
    writer.write(1, 1);
    writer.write(0, 3);
    writer.write_bits(header);
    writer.write_bits(body);
    let decoded = vp8l::decode(&writer.into_bytes()).expect("a valid stream");
    assert_eq!((decoded.width, decoded.height), (width, height));
    decoded
}

pub fn argb(decoded: &Decoded) -> Vec<Argb> {
    let pixels = decoded.pixels.iter();
    pixels
        .map(|&[r, g, b, a]| Argb::from_be_bytes([a, r, g, b]))
        .collect()
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Writing of bits, the least significant first.

/// A sequence of bits of any length. The unused bits of the last byte are 0.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bits {
    bytes: Vec<u8>,
    len: u64,
}

impl Bits {
    /// Number of bits.
    #[must_use]
    pub const fn len(&self) -> u64 {
        self.len
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Packs values into bytes, starting from the least significant bit.
#[derive(Debug, Default)]
pub struct BitWriter {
    bytes: Vec<u8>,
    /// Bits not yet in `bytes`; those above `pending` are 0.
    buffer: u64,
    /// Number of bits in `buffer`, less than 32 between calls.
    pending: u32,
}

impl BitWriter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Continues after `bytes`.
    #[must_use]
    pub fn after(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            ..Self::default()
        }
    }

    /// Number of bits written.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.bytes.len() as u64 * 8 + u64::from(self.pending)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Writes the low `count` bits of `value`; the others must be 0. At most
    /// 32 bits.
    #[inline]
    pub fn write(&mut self, value: u32, count: u32) {
        debug_assert!(count <= 32 && u64::from(value) >> count == 0);
        self.buffer |= u64::from(value) << self.pending;
        self.pending += count;
        if self.pending >= 32 {
            let [a, b, c, d, ..] = self.buffer.to_le_bytes();
            self.bytes.extend_from_slice(&[a, b, c, d]);
            self.buffer >>= 32_u32;
            self.pending -= 32;
        }
    }

    /// Writes zeros up to the next byte boundary.
    pub fn align(&mut self) {
        self.write(0, self.pending.wrapping_neg() % 8);
    }

    /// Writes whole bytes, at any position.
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        if self.pending.is_multiple_of(8) {
            while self.pending > 0 {
                self.bytes.push(self.buffer.to_le_bytes()[0]);
                self.buffer >>= 8_u32;
                self.pending -= 8;
            }
            self.bytes.extend_from_slice(bytes);
            return;
        }
        let (words, rest) = bytes.as_chunks();
        for &word in words {
            self.write(u32::from_le_bytes(word), 32);
        }
        for &byte in rest {
            self.write(u32::from(byte), 8);
        }
    }

    /// Writes a sequence of bits, at any position.
    pub fn write_bits(&mut self, bits: &Bits) {
        let partial = bits.len % 8;
        match bits.bytes.split_last() {
            Some((&last, whole)) if partial != 0 => {
                self.write_bytes(whole);
                for i in 0..partial {
                    self.write(u32::from(last >> i & 1), 1);
                }
            }
            _ => self.write_bytes(&bits.bytes),
        }
    }

    /// The bits written so far.
    #[must_use]
    pub fn into_bits(self) -> Bits {
        let len = self.len();
        Bits {
            bytes: self.into_bytes(),
            len,
        }
    }

    /// The bytes written so far; the last one is completed with zeros.
    #[must_use]
    pub fn into_bytes(mut self) -> Vec<u8> {
        self.align();
        self.write_bytes(&[]);
        self.bytes
    }
}

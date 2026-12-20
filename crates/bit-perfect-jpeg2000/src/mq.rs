// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The adaptive binary arithmetic coder of the standard (annex C).

/// The contexts that the coefficients of a block use.
pub const CONTEXTS: usize = 19;
/// Context of the runs of four coefficients.
pub const RUN: u8 = 17;
/// Context of the bits without statistics.
pub const UNIFORM: u8 = 18;

/// Table C.2: probability of the less probable symbol, next state after the
/// more and after the less probable one, and if the two symbols are swapped.
const STATES: [(u16, u8, u8, bool); 47] = [
    (0x5601, 1, 1, true),
    (0x3401, 2, 6, false),
    (0x1801, 3, 9, false),
    (0x0ac1, 4, 12, false),
    (0x0521, 5, 29, false),
    (0x0221, 38, 33, false),
    (0x5601, 7, 6, true),
    (0x5401, 8, 14, false),
    (0x4801, 9, 14, false),
    (0x3801, 10, 14, false),
    (0x3001, 11, 17, false),
    (0x2401, 12, 18, false),
    (0x1c01, 13, 20, false),
    (0x1601, 29, 21, false),
    (0x5601, 15, 14, true),
    (0x5401, 16, 14, false),
    (0x5101, 17, 15, false),
    (0x4801, 18, 16, false),
    (0x3801, 19, 17, false),
    (0x3401, 20, 18, false),
    (0x3001, 21, 19, false),
    (0x2801, 22, 19, false),
    (0x2401, 23, 20, false),
    (0x2201, 24, 21, false),
    (0x1c01, 25, 22, false),
    (0x1801, 26, 23, false),
    (0x1601, 27, 24, false),
    (0x1401, 28, 25, false),
    (0x1201, 29, 26, false),
    (0x1101, 30, 27, false),
    (0x0ac1, 31, 28, false),
    (0x09c1, 32, 29, false),
    (0x08a1, 33, 30, false),
    (0x0521, 34, 31, false),
    (0x0441, 35, 32, false),
    (0x02a1, 36, 33, false),
    (0x0221, 37, 34, false),
    (0x0141, 38, 35, false),
    (0x0111, 39, 36, false),
    (0x0085, 40, 37, false),
    (0x0049, 41, 38, false),
    (0x0025, 42, 39, false),
    (0x0015, 43, 40, false),
    (0x0009, 44, 41, false),
    (0x0005, 45, 42, false),
    (0x0001, 45, 43, false),
    (0x5601, 46, 46, false),
];

/// A state together with its more probable symbol: their index in the table
/// is twice the state, plus the symbol.
#[derive(Clone, Copy)]
struct Entry {
    probability: u32,
    next_more: u8,
    next_less: u8,
}

const TABLE: [Entry; 94] = {
    let mut table = [Entry {
        probability: 0,
        next_more: 0,
        next_less: 0,
    }; 94];
    let mut i = 0_u8;
    while i < 94 {
        let (probability, more, less, swap) = STATES[(i / 2) as usize];
        let symbol = i % 2;
        table[i as usize] = Entry {
            probability: probability as u32,
            next_more: more * 2 + symbol,
            next_less: less * 2 + if swap { 1 - symbol } else { symbol },
        };
        i += 1;
    }
    table
};

/// The bits of the code register below the carry.
const BELOW_CARRY: u64 = (1 << 27) - 1;

pub struct MqEncoder {
    /// The size of the interval.
    a: u32,
    /// The start of the interval, with the bits not written yet.
    c: u32,
    /// Shifts before the next byte is ready.
    count: u32,
    /// The bytes written, after one that is not part of them: the standard
    /// changes the last byte when there is a carry.
    bytes: Vec<u8>,
    contexts: [u8; CONTEXTS],
}

impl MqEncoder {
    pub fn new() -> Self {
        let mut contexts = [0; CONTEXTS];
        contexts[0] = 4 * 2;
        contexts[usize::from(RUN)] = 3 * 2;
        contexts[usize::from(UNIFORM)] = 46 * 2;
        Self {
            a: 0x8000,
            c: 0,
            count: 12,
            bytes: vec![0],
            contexts,
        }
    }

    #[inline]
    pub fn encode(&mut self, context: u8, bit: u32) {
        let state = &mut self.contexts[usize::from(context)];
        let entry = TABLE[usize::from(*state)];
        let probability = entry.probability;
        let rest = self.a - probability;
        let more = u32::from(*state & 1) == bit;
        // The interval keeps its upper part, the more probable symbol, unless
        // that part is smaller: then the two parts are exchanged.
        let upper = (rest < probability) != more;
        self.a = if upper { rest } else { probability };
        self.c += if upper { probability } else { 0 };
        // Without renormalization the state stays.
        let next = if more {
            entry.next_more
        } else {
            entry.next_less
        };
        let stays = more && rest & 0x8000 != 0;
        *state = if stays { *state } else { next };
        self.renormalize();
    }

    #[inline]
    fn renormalize(&mut self) {
        // The interval goes back to 16 bits.
        let mut shift = self.a.leading_zeros() - 16;
        self.a <<= shift;
        while shift >= self.count {
            self.c <<= self.count;
            shift -= self.count;
            self.byte_out();
        }
        self.c <<= shift;
        self.count -= shift;
    }

    fn last(&mut self) -> &mut u8 {
        self.bytes.last_mut().expect("there is always one")
    }

    /// After a byte 0xFF the next has only seven bits, so that a carry stops
    /// there and no marker appears.
    fn byte_out(&mut self) {
        if *self.last() != 0xff && self.c >= 1 << 27_u32 {
            *self.last() += 1;
            self.c -= 1 << 27_u32;
        }
        let kept = if *self.last() == 0xff { 20 } else { 19 };
        self.bytes.push((self.c >> kept).to_le_bytes()[0]);
        self.c &= (1 << kept) - 1;
        self.count = 27 - kept;
    }

    /// The shortest bytes that decode to the symbols encoded. The decoder
    /// reads ones after the end, so the code is any number in the interval
    /// that ends with ones.
    pub fn finish(mut self) -> Vec<u8> {
        // The interval, both ends included.
        let mut low = u64::from(self.c) << self.count;
        let mut high = (u64::from(self.c + self.a) << self.count) - 1;
        loop {
            if *self.last() != 0xff && low > BELOW_CARRY {
                *self.last() += 1;
                low -= BELOW_CARRY + 1;
                high -= BELOW_CARRY + 1;
            }
            if low <= BELOW_CARRY && BELOW_CARRY <= high {
                break;
            }
            let kept = if *self.last() == 0xff { 20_u32 } else { 19_u32 };
            // The largest byte that, followed by ones, is not above.
            let byte = ((high + 1) >> kept).checked_sub(1);
            if let Some(byte) = byte.filter(|byte| ((byte + 1) << kept) > low) {
                self.bytes.push(byte.to_le_bytes()[0]);
                break;
            }
            let byte = low >> kept;
            self.bytes.push(byte.to_le_bytes()[0]);
            let shift = 27 - kept;
            low = (low - (byte << kept)) << shift;
            high = ((high - (byte << kept) + 1) << shift) - 1;
        }
        // What the decoder would read anyway.
        loop {
            match self.bytes[1..] {
                [.., 0xff] => self.bytes.truncate(self.bytes.len() - 1),
                [.., 0xff, 0x7f] => self.bytes.truncate(self.bytes.len() - 2),
                _ => break,
            }
        }
        self.bytes.remove(0);
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use bit_perfect_conformance::j2k::MqDecoder;

    use super::*;

    /// The test sequence of the standard, up to its ending, which can be
    /// shorter.
    #[test]
    fn the_sequence_of_the_standard() {
        let plain = [
            0x00_u8, 0x02, 0x00, 0x51, 0x00, 0x00, 0x00, 0xc0, 0x03, 0x52, 0x87, 0x2a, 0xaa, 0xaa,
            0xaa, 0xaa, 0x82, 0xc0, 0x20, 0x00, 0xfc, 0xd7, 0x9e, 0xf6, 0xbf, 0x7f, 0xed, 0x90,
            0x4f, 0x46, 0xa3, 0xbf,
        ];
        let expected = [
            0x84_u8, 0xc7, 0x3b, 0xfc, 0xe1, 0xa1, 0x43, 0x04, 0x02, 0x20, 0x00, 0x00, 0x41, 0x0d,
            0xbb, 0x86, 0xf4, 0x31, 0x7f, 0xff, 0x88, 0xff, 0x37, 0x47, 0x1a, 0xdb, 0x6a, 0xdf,
        ];
        let mut encoder = MqEncoder::new();
        for byte in plain {
            for i in (0..8_u32).rev() {
                encoder.encode(1, u32::from(byte >> i & 1));
            }
        }
        let coded = encoder.finish();
        assert_eq!(coded[..26], expected[..26]);
        assert!(coded.len() <= expected.len(), "{coded:02x?}");
    }

    /// Short sequences of every kind, so that every ending is met.
    #[test]
    fn every_ending_decodes() {
        let mut random = 1_u32;
        let mut empty = 0_u32;
        for case in 0..30_000_u32 {
            let length = case % 97;
            let skew = case / 97 % 9;
            let symbols: Vec<(u8, u32)> = (0..length)
                .map(|_| {
                    random = random.wrapping_mul(0x915f_77f5).wrapping_add(0x3c6e_f35f);
                    let context = (random >> 27).to_le_bytes()[0] % 19;
                    (
                        context,
                        u32::from(random >> 8_u32 & 0xff >= 1 << skew >> 1_u32),
                    )
                })
                .collect();
            let mut encoder = MqEncoder::new();
            for &(context, bit) in &symbols {
                encoder.encode(context, bit);
            }
            let coded = encoder.finish();
            empty += u32::from(coded.is_empty());
            assert_ne!(coded.last(), Some(&0xff));
            for pair in coded.windows(2) {
                assert!(pair[0] != 0xff || pair[1] < 0x90, "a marker");
            }
            let decodes = |coded: &[u8]| {
                let mut decoder = MqDecoder::new(coded);
                symbols
                    .iter()
                    .all(|&(context, bit)| decoder.decode(context.into()) == bit)
            };
            assert!(decodes(&coded), "case {case}");
            // No prefix is enough.
            if let Some((_, shorter)) = coded.split_last() {
                assert!(!decodes(shorter), "case {case} could be shorter");
            }
        }
        assert!(empty > 0);
    }
}

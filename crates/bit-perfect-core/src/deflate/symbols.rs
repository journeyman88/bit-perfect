// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Literals, matches and their symbols (RFC 1951, section 3.2.5).

pub const MIN_MATCH: u32 = 3;
pub const MAX_MATCH: u32 = 258;

pub const LITLEN_SYMBOLS: usize = 286;
pub const DISTANCE_SYMBOLS: usize = 30;
pub const END_OF_BLOCK: usize = 256;

/// A literal byte, or a match: a length and a distance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token(u32);

impl Token {
    const LENGTH_BITS: u32 = 9;

    #[inline]
    pub fn literal(byte: u8) -> Self {
        Self(u32::from(byte))
    }

    /// `distance` must not be 0.
    #[inline]
    pub fn new_match(length: u32, distance: u32) -> Self {
        debug_assert!((MIN_MATCH..=MAX_MATCH).contains(&length));
        debug_assert!((1..=32768).contains(&distance));
        Self(distance << Self::LENGTH_BITS | length)
    }

    /// The same match with another length, not longer than its own.
    #[inline]
    pub fn with_length(self, length: usize) -> Self {
        let (own, distance) = self.parts();
        debug_assert!(distance > 0 && length <= own as usize);
        // The difference is below 2^9, so the distance does not change.
        Self(self.0 - (own - u32::try_from(length).unwrap_or(own)))
    }

    /// Length and distance; for a literal, the byte and 0.
    #[inline]
    pub fn parts(self) -> (u32, u32) {
        (
            self.0 & ((1 << Self::LENGTH_BITS) - 1),
            self.0 >> Self::LENGTH_BITS,
        )
    }

    /// How many bytes it stands for.
    #[inline]
    pub fn span(self) -> usize {
        match self.parts() {
            (_, 0) => 1,
            (length, _) => length as usize,
        }
    }
}

/// A symbol and the bits that follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coded {
    pub symbol: usize,
    pub extra: u32,
    pub extra_bits: u32,
}

#[inline]
pub fn length_symbol(length: u32) -> Coded {
    let n = length - MIN_MATCH;
    let (symbol, extra_bits) = if length == MAX_MATCH {
        (285, 0)
    } else if n < 8 {
        (257 + n, 0)
    } else {
        let bits = n.ilog2() - 2;
        (257 + 4 * bits + (n >> bits), bits)
    };
    Coded {
        symbol: symbol as usize,
        extra: n & ((1 << extra_bits) - 1),
        extra_bits,
    }
}

#[inline]
pub fn distance_symbol(distance: u32) -> Coded {
    let n = distance - 1;
    let (symbol, extra_bits) = if n < 4 {
        (n, 0)
    } else {
        let bits = n.ilog2() - 1;
        (2 * bits + (n >> bits), bits)
    };
    Coded {
        symbol: symbol as usize,
        extra: n & ((1 << extra_bits) - 1),
        extra_bits,
    }
}

/// Extra bits of a symbol for lengths, counted from 257.
pub fn length_extra_bits(symbol: usize) -> u32 {
    const BITS: [u32; LITLEN_SYMBOLS - 257] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    BITS[symbol]
}

/// Extra bits of a symbol for distances.
pub fn distance_extra_bits(symbol: usize) -> u32 {
    const BITS: [u32; DISTANCE_SYMBOLS] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    BITS[symbol]
}

/// How many times each symbol occurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Histogram {
    pub litlen: [u32; LITLEN_SYMBOLS],
    pub distance: [u32; DISTANCE_SYMBOLS],
}

impl Histogram {
    pub const EMPTY: Self = Self {
        litlen: [0; LITLEN_SYMBOLS],
        distance: [0; DISTANCE_SYMBOLS],
    };

    pub fn of(tokens: &[Token]) -> Self {
        let mut histogram = Self::EMPTY;
        for token in tokens {
            match token.parts() {
                (byte, 0) => histogram.litlen[byte as usize] += 1,
                (length, distance) => {
                    histogram.litlen[length_symbol(length).symbol] += 1;
                    histogram.distance[distance_symbol(distance).symbol] += 1;
                }
            }
        }
        histogram
    }

    pub fn add(&mut self, other: &Self) {
        for (a, b) in self.litlen.iter_mut().zip(&other.litlen) {
            *a += b;
        }
        for (a, b) in self.distance.iter_mut().zip(&other.distance) {
            *a += b;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every value is coded by the symbol whose range contains it, and the
    /// ranges follow one another as in the tables of the RFC.
    #[test]
    fn symbols_cover_all_values() {
        let mut base = 0_u32;
        for symbol in 0..DISTANCE_SYMBOLS {
            let extra_bits = distance_extra_bits(symbol);
            for extra in 0..1_u32 << extra_bits {
                let coded = Coded {
                    symbol,
                    extra,
                    extra_bits,
                };
                assert_eq!(distance_symbol(base + extra + 1), coded);
            }
            base += 1 << extra_bits;
        }
        assert_eq!(base, 32768);

        let mut base = MIN_MATCH;
        for symbol in 0..28_usize {
            let extra_bits = length_extra_bits(symbol);
            for extra in 0..1_u32 << extra_bits {
                // Length 258 has a symbol of its own.
                if base + extra < MAX_MATCH {
                    let coded = Coded {
                        symbol: symbol + 257,
                        extra,
                        extra_bits,
                    };
                    assert_eq!(length_symbol(base + extra), coded);
                }
            }
            base += 1 << extra_bits;
        }
        let coded = Coded {
            symbol: 285,
            extra: 0,
            extra_bits: 0,
        };
        assert_eq!(length_symbol(MAX_MATCH), coded);
    }

    #[test]
    fn tokens_keep_their_parts() {
        assert_eq!(Token::literal(255).parts(), (255, 0));
        assert_eq!(Token::new_match(258, 32768).parts(), (258, 32768));
        assert_eq!(Token::literal(200).span(), 1);
        assert_eq!(Token::new_match(200, 1).span(), 200);
    }
}

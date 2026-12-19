// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! What the stream of an image is made of.

use crate::source::Argb;

/// The longest repetition.
pub const MAX_COPY: usize = 4096;
/// The symbols for the lengths of repetitions.
pub const LENGTH_SYMBOLS: usize = 24;
/// The symbols for their distances.
pub const DISTANCE_SYMBOLS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Literal(Argb),
    /// The color in this slot of the cache.
    Cached(u16),
    Copy {
        length: u16,
        /// As in the stream: the first 120 are nearby positions.
        distance: u32,
    },
}

impl Token {
    /// How many pixels it stands for.
    #[inline]
    pub fn span(self) -> usize {
        match self {
            Self::Literal(_) | Self::Cached(_) => 1,
            Self::Copy { length, .. } => usize::from(length),
        }
    }
}

/// A number as a symbol followed by extra bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefixed {
    pub symbol: usize,
    pub extra: u32,
    pub extra_bits: u32,
}

/// The form of a length or of a distance, from 1.
#[inline]
pub fn prefixed(value: u32) -> Prefixed {
    let value = value - 1;
    if value < 4 {
        return Prefixed {
            symbol: value as usize,
            extra: 0,
            extra_bits: 0,
        };
    }
    let high = value.ilog2();
    let extra_bits = high - 1;
    Prefixed {
        symbol: (2 * high + (value >> extra_bits & 1)) as usize,
        extra: value & ((1 << extra_bits) - 1),
        extra_bits,
    }
}

/// The extra bits after a symbol.
#[inline]
pub const fn extra_bits(symbol: usize) -> u32 {
    if symbol < 4 {
        0
    } else {
        SMALL[(symbol - 2) >> 1_u32]
    }
}

/// The first numbers, as `u32`.
const SMALL: [u32; 20] = {
    let mut numbers = [0_u32; 20];
    let mut i = 1_usize;
    while i < 20 {
        numbers[i] = numbers[i - 1] + 1;
        i += 1;
    }
    numbers
};

/// The largest value that each length symbol can start.
pub const LAST_LENGTH: [usize; LENGTH_SYMBOLS] = {
    let mut last = [0_usize; LENGTH_SYMBOLS];
    let mut symbol = 0_usize;
    while symbol < LENGTH_SYMBOLS {
        last[symbol] = if symbol < 4 {
            symbol + 1
        } else {
            (3 + (symbol & 1)) << extra_bits(symbol)
        };
        symbol += 1;
    }
    last
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_and_extra_bits_give_back_the_value() {
        for value in (1..5000_u32).chain([1 << 20_u32, (1 << 20_u32) - 1]) {
            let Prefixed {
                symbol,
                extra,
                extra_bits: bits,
            } = prefixed(value);
            assert!(extra < 1 << bits && bits == extra_bits(symbol));
            let start = if symbol < 4 {
                symbol as u64
            } else {
                (2 + (symbol as u64 & 1)) << bits
            };
            assert_eq!(start + u64::from(extra) + 1, u64::from(value));
        }
        assert_eq!(prefixed(1 << 20).symbol, DISTANCE_SYMBOLS - 1);
        assert_eq!(LAST_LENGTH[..7], [1, 2, 3, 4, 6, 8, 12]);
        assert_eq!(LAST_LENGTH[LENGTH_SYMBOLS - 1], MAX_COPY);
    }
}

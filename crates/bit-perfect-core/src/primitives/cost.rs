// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Estimates of the size of coded symbols, in fixed point.
//!
//! The values are a convention: what matters is that they are the same on
//! every machine.

/// Fractional bits of [`log2`].
pub const LOG2_FRACTION_BITS: u32 = 16;

/// Bits of the argument, after the first, that the table distinguishes.
const TABLE_BITS: u32 = 10;

/// The fraction of the logarithm of 1 + i / 1024.
static TABLE: [u32; 1 << TABLE_BITS] = table();

const fn table() -> [u32; 1 << TABLE_BITS] {
    let mut table = [0_u32; 1 << TABLE_BITS];
    let mut i = 0_u32;
    while i < 1 << TABLE_BITS {
        // The number from 1 to 2, with 31 fractional bits. Squaring it
        // doubles the logarithm, whose next bit is 1 if the square reaches 2.
        let mut x = ((1 << TABLE_BITS) + i as u64) << (31 - TABLE_BITS);
        let mut fraction = 0_u32;
        let mut bit = 0_u32;
        while bit < LOG2_FRACTION_BITS {
            x = (x * x) >> 31_u32;
            fraction <<= 1_u32;
            if x >> 32_u32 != 0 {
                fraction |= 1;
                x >>= 1_u32;
            }
            bit += 1;
        }
        table[i as usize] = fraction;
        i += 1;
    }
    table
}

/// The base-2 logarithm of `x`, rounded down, with [`LOG2_FRACTION_BITS`]
/// fractional bits. It never decreases as `x` grows. `x` must not be 0.
#[inline]
#[must_use]
pub fn log2(x: u32) -> u32 {
    debug_assert!(x != 0);
    let exponent = x.ilog2();
    // The first bit goes to the top and out.
    let fraction = (x << (31 - exponent)) & (u32::MAX >> 1_u32);
    (exponent << LOG2_FRACTION_BITS) + TABLE[(fraction >> (31 - TABLE_BITS)) as usize]
}

/// The size, with [`LOG2_FRACTION_BITS`] fractional bits, that an ideal code
/// gives to symbols that occur `frequencies` times.
#[must_use]
pub fn entropy(frequencies: &[u32]) -> u64 {
    let mut total = 0_u32;
    let mut saved = 0_u64;
    for &f in frequencies {
        if f > 0 {
            total += f;
            saved += u64::from(f) * u64::from(log2(f));
        }
    }
    if total == 0 {
        return 0;
    }
    // The logarithms are rounded, so the difference could go below 0.
    (u64::from(total) * u64::from(log2(total))).saturating_sub(saved)
}

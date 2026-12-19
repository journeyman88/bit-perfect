// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

/// The checksum of RFC 1950.
pub fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65521;
    /// The most bytes that can be added before the sums overflow.
    const RUN: usize = 5552;
    let (mut a, mut b) = (1_u32, 0_u32);
    for run in data.chunks(RUN) {
        for &byte in run {
            a += u32::from(byte);
            b += a;
        }
        a %= MODULUS;
        b %= MODULUS;
    }
    b << 16_u32 | a
}

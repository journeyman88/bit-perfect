// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Length-limited canonical Huffman codes.

/// The longest code supported, in bits.
pub const MAX_LENGTH: u8 = 15;

/// The lengths of an optimal prefix code in which no code is longer than
/// `max_length` bits. Symbols with frequency 0 get length 0, and a symbol
/// alone gets 1.
///
/// Panics if the symbols are too many for `max_length`.
#[must_use]
pub fn code_lengths(frequencies: &[u32], max_length: u8) -> Vec<u8> {
    assert!((1..=MAX_LENGTH).contains(&max_length));
    let mut lengths = vec![0_u8; frequencies.len()];
    // Sorted by frequency, then by symbol: no two items are equal.
    let mut leaves: Vec<(u32, usize)> = frequencies
        .iter()
        .enumerate()
        .filter(|&(_, &f)| f > 0)
        .map(|(symbol, &f)| (f, symbol))
        .collect();
    leaves.sort_unstable();
    let n = leaves.len();
    assert!(n <= 1 << max_length, "too many symbols");
    if n <= 2 {
        for &(_, symbol) in &leaves {
            lengths[symbol] = 1;
        }
        return lengths;
    }

    // Package-merge. Each row lists, by weight, the leaves and the pairs of
    // the row before; only whether an item is a pair must be remembered.
    let mut weights: Vec<u64> = leaves.iter().map(|&(f, _)| u64::from(f)).collect();
    let mut rows: Vec<Vec<bool>> = vec![vec![false; n]];
    for _ in 1..max_length {
        let mut merged = Vec::with_capacity(2 * n);
        let mut is_pair = Vec::with_capacity(2 * n);
        let mut next_leaf = leaves.iter().map(|&(f, _)| u64::from(f)).peekable();
        for pair in weights.as_chunks().0.iter().map(|[a, b]| a + b) {
            while let Some(leaf) = next_leaf.next_if(|&leaf| leaf <= pair) {
                merged.push(leaf);
                is_pair.push(false);
            }
            merged.push(pair);
            is_pair.push(true);
        }
        for leaf in next_leaf {
            merged.push(leaf);
            is_pair.push(false);
        }
        weights = merged;
        rows.push(is_pair);
    }

    // The solution is the first 2n - 2 items of the last row, with what their
    // pairs contain. A symbol is as long as the number of rows it is taken in.
    let mut taken = 2 * n - 2;
    for row in rows.iter().rev() {
        let pairs = row[..taken].iter().filter(|&&is_pair| is_pair).count();
        for &(_, symbol) in &leaves[..taken - pairs] {
            lengths[symbol] += 1;
        }
        taken = 2 * pairs;
    }
    lengths
}

/// Gives a length to unused symbols until the code has two, for the decoders
/// that reject a code with fewer.
///
/// Panics if there are fewer than two symbols.
pub fn complete(lengths: &mut [u8]) {
    let mut used = lengths.iter().filter(|&&l| l > 0).count();
    for length in lengths.iter_mut() {
        if used >= 2 {
            return;
        }
        if *length == 0 {
            *length = 1;
            used += 1;
        }
    }
    assert!(used >= 2, "a code needs two symbols");
}

/// The canonical codes for `lengths`, with the bits reversed: the first bit of
/// the code is the least significant, ready to be written.
#[must_use]
pub fn canonical_codes(lengths: &[u8]) -> Vec<u16> {
    let mut count = [0_u16; MAX_LENGTH as usize + 1];
    for &length in lengths {
        count[usize::from(length)] += 1;
    }
    count[0] = 0;
    let mut next = [0_u16; MAX_LENGTH as usize + 2];
    for length in 1..=usize::from(MAX_LENGTH) {
        // It overflows only past the last code, which is never used.
        next[length + 1] = next[length].wrapping_add(count[length]).wrapping_mul(2);
    }
    lengths
        .iter()
        .map(|&length| {
            if length == 0 {
                return 0;
            }
            let code = next[usize::from(length)];
            next[usize::from(length)] = code.wrapping_add(1);
            code.reverse_bits() >> (16 - u32::from(length))
        })
        .collect()
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The cache of recent colors.
//!
//! What it contains at each position depends only on the pixels before, not on
//! how they are stored.

use crate::histogram::Alphabets;
use crate::source::Argb;
use crate::token::{LENGTH_SYMBOLS, Token, prefixed};

/// For a pixel that is not in the cache.
pub const MISS: u16 = u16::MAX;

#[inline]
fn slot(pixel: Argb, bits: u32) -> usize {
    (pixel.wrapping_mul(0x1e35_a7bd) >> (32 - bits)) as usize
}

/// The slot where each pixel is found in a cache of 2^`bits` colors, or
/// [`MISS`]. Empty without a cache.
pub fn hits(pixels: &[Argb], bits: u32) -> Vec<u16> {
    if bits == 0 {
        return Vec::new();
    }
    let mut cache = vec![0; 1 << bits];
    pixels
        .iter()
        .map(|&pixel| {
            let slot = slot(pixel, bits);
            let entry = &mut cache[slot];
            if *entry == pixel {
                u16::try_from(slot).expect("at most 11 bits")
            } else {
                *entry = pixel;
                MISS
            }
        })
        .collect()
}

/// The histogram of the tokens, if the single pixels that are in a cache of
/// 2^`bits` colors were stored as their slots.
pub fn histogram(pixels: &[Argb], tokens: &[Token], bits: u32) -> Vec<u32> {
    let alphabets = Alphabets::new(bits);
    let mut all = vec![0_u32; alphabets.len()];
    let mut literals = [[0_u32; 256]; 4];
    let mut cache: Vec<Argb> = vec![0; 1 << bits];
    let mut slots = vec![0_u32; 1 << bits];
    let mut rest = pixels;
    for &token in tokens {
        let (these, after) = rest.split_at(token.span());
        rest = after;
        if let Token::Copy { length, distance } = token {
            all[256 + prefixed(u32::from(length)).symbol] += 1;
            all[alphabets.distance() + prefixed(distance).symbol] += 1;
            if bits > 0 {
                for &pixel in these {
                    cache[slot(pixel, bits)] = pixel;
                }
            }
            continue;
        }
        let pixel = these[0];
        if bits > 0 {
            let slot = slot(pixel, bits);
            if cache[slot] == pixel {
                slots[slot] += 1;
                continue;
            }
            cache[slot] = pixel;
        }
        for (counts, value) in literals.iter_mut().zip(pixel.to_le_bytes()) {
            counts[usize::from(value)] += 1;
        }
    }
    let [blue, green, red, alpha] = &literals;
    all[..256].copy_from_slice(green);
    if bits > 0 {
        all[256 + LENGTH_SYMBOLS..alphabets.red()].copy_from_slice(&slots);
    }
    all[alphabets.red()..alphabets.blue()].copy_from_slice(red);
    all[alphabets.blue()..alphabets.alpha()].copy_from_slice(blue);
    all[alphabets.alpha()..alphabets.distance()].copy_from_slice(alpha);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Noise;

    #[test]
    fn the_histogram_is_that_of_the_tokens_with_the_cache() {
        let mut noise = Noise(5);
        let colors: Vec<Argb> = (0..60_u32).map(|_| noise.color()).collect();
        let (mut pixels, mut tokens) = (Vec::new(), Vec::new());
        for i in 0..3000_u32 {
            let length = if i % 5 == 4 { noise.below(9) + 1 } else { 1 };
            let start = pixels.len();
            pixels.extend((0..length).map(|_| colors[noise.below(60) as usize]));
            tokens.push(match i % 5 {
                4 => Token::Copy {
                    length: u16::try_from(length).unwrap(),
                    distance: i + 1,
                },
                // Left by another size of the cache.
                3 => Token::Cached(1),
                _ => Token::Literal(pixels[start]),
            });
        }
        for bits in 0..=11 {
            let hits = hits(&pixels, bits);
            let mut position = 0_usize;
            let mut stored = tokens.clone();
            for token in &mut stored {
                if !matches!(token, Token::Copy { .. }) {
                    *token = match hits.get(position) {
                        Some(&slot) if slot != MISS => Token::Cached(slot),
                        _ => Token::Literal(pixels[position]),
                    };
                }
                position += token.span();
            }
            let expected = Alphabets::new(bits).histogram(&stored);
            assert_eq!(histogram(&pixels, &tokens, bits), expected, "{bits}");
        }
    }

    #[test]
    fn hits_have_the_color_stored_last() {
        let mut noise = Noise(3);
        let colors: Vec<Argb> = (0..60_u32).map(|_| noise.color()).collect();
        let pixels: Vec<Argb> = (0..5000_u32)
            .map(|_| colors[noise.below(60) as usize])
            .collect();
        assert!(hits(&pixels, 0).is_empty());
        for bits in 1..=11 {
            let hits = hits(&pixels, bits);
            assert!(hits.iter().any(|&slot| slot != MISS), "{bits}");
            for (i, &hit) in hits.iter().enumerate() {
                let slot_of = |pixel: Argb| slot(pixel, bits);
                let last = pixels[..i]
                    .iter()
                    .rev()
                    .find(|&&p| slot_of(p) == slot_of(pixels[i]));
                let expected = last == Some(&pixels[i]);
                assert_eq!(hit != MISS, expected);
                assert!(hit == MISS || usize::from(hit) == slot_of(pixels[i]));
            }
        }
    }
}

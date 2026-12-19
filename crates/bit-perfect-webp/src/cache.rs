// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The cache of recent colors.
//!
//! What it contains at each position depends only on the pixels before, not on
//! how they are stored.

use crate::source::Argb;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Noise;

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

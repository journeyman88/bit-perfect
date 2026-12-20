// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The pixels as a sequence of chunks.
//!
//! What a chunk can refer to depends only on the pixels before it, not on how
//! they are stored, so the shortest chunk for each pixel gives the shortest
//! sequence. The exception is opaque black at the beginning: a run does not put
//! it in the table, as in the reference implementation, while some decoders do.

use std::ops::Range;

use bit_perfect_core::primitives::parallel;
use bit_perfect_core::primitives::pixels::{Sample, groups, rgba, with_pixels};
use bit_perfect_core::{EncodeError, ImageView};

const INDEX: u8 = 0x00;
const DIFF: u8 = 0x40;
const LUMA: u8 = 0x80;
const RUN: u8 = 0xc0;
const RGB: u8 = 0xfe;
const RGBA: u8 = 0xff;

/// The longest run: two more lengths would be the tags of RGB and RGBA.
const LONGEST_RUN: usize = 62;

/// How many pixels are written to a buffer before it joins the rest.
const BLOCK: usize = 512;

/// With fewer parts, one pass on one thread is faster. Only for speed: the
/// result does not depend on it.
const PARALLEL_PARTS: usize = 4;

/// An image as chunks.
pub struct Chunks {
    pub data: Vec<u8>,
    /// Alpha is at its maximum in every pixel.
    pub opaque: bool,
}

/// What a decoder knows before a pixel, and what is not written yet.
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    /// The last color at each position, red, green, blue and alpha from the
    /// low byte.
    table: [u32; 64],
    previous: [u8; 4],
    /// How many pixels equal to `previous` still need a run, below 62.
    run: usize,
}

const START: State = State {
    table: [0; 64],
    previous: [0, 0, 0, u8::MAX],
    run: 0,
};

/// # Errors
///
/// [`EncodeError::UnsupportedBitDepth`] if some sample needs 16 bits.
pub fn encode(image: ImageView<'_>, single_thread: bool) -> Result<Chunks, EncodeError> {
    let mut parts = groups(image.width() as usize * image.height() as usize, 4);
    if single_thread || parts.len() < PARALLEL_PARTS {
        parts.clear();
    }
    with_pixels!(image, encode_parts(&parts)).ok_or(EncodeError::UnsupportedBitDepth {
        bit_depth: 16,
        max_bit_depth: 8,
    })
}

/// Encodes the parts in parallel. With fewer than two, encodes all the pixels
/// in one pass on this thread. Nothing if some sample needs 16 bits.
fn encode_parts<T: Sample, const C: usize>(
    pixels: &[[T; C]],
    parts: &[Range<usize>],
) -> Option<Chunks> {
    if parts.len() < 2 {
        let mut state = START;
        let mut chunks = encode_part(pixels, &mut state)?;
        if state.run > 0 {
            chunks.data.push(run_chunk(state.run));
        }
        return Some(chunks);
    }
    let ends = parallel::map(parts, false, |part| End::new(pixels, part.clone()));
    let mut state = START;
    let mut work: Vec<(Range<usize>, State)> = Vec::with_capacity(parts.len());
    for (part, end) in parts.iter().zip(&ends) {
        let before = state.clone();
        end.apply(&mut state);
        work.push((part.clone(), before));
    }
    let encoded = parallel::map(&work, false, |(part, before)| {
        encode_part(&pixels[part.clone()], &mut before.clone())
    });
    let encoded: Vec<Chunks> = encoded.into_iter().collect::<Option<_>>()?;
    let length: usize = encoded.iter().map(|chunks| chunks.data.len()).sum();
    let mut all = Chunks {
        data: Vec::with_capacity(length + 1),
        opaque: true,
    };
    for chunks in encoded {
        all.data.extend(chunks.data);
        all.opaque &= chunks.opaque;
    }
    if state.run > 0 {
        all.data.push(run_chunk(state.run));
    }
    Some(all)
}

/// How some consecutive pixels change the state, found without encoding them.
struct End {
    /// The positions that change, with their last color.
    table: [Option<u32>; 64],
    previous: [u8; 4],
    /// How many pixels at the end are equal to the one before them.
    equal: usize,
    /// All of them are.
    all_equal: bool,
}

impl End {
    fn new<T: Sample, const C: usize>(pixels: &[[T; C]], part: Range<usize>) -> Self {
        let color = |pixel: &[T; C]| rgba(pixel).map(Sample::high);
        let mut end = Self {
            table: [None; 64],
            previous: color(&pixels[part.end - 1]),
            equal: 0,
            all_equal: true,
        };
        let mut left = 64_u32;
        let mut next = end.previous;
        // From the last pixel, until each position has a color.
        for i in part.rev() {
            let current = next;
            next = if i == 0 {
                START.previous
            } else {
                color(&pixels[i - 1])
            };
            if current == next {
                end.equal += usize::from(end.all_equal);
                continue;
            }
            end.all_equal = false;
            let entry = &mut end.table[usize::from(position(current))];
            if entry.is_none() {
                *entry = Some(u32::from_le_bytes(current));
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
        end
    }

    fn apply(&self, state: &mut State) {
        for (entry, last) in state.table.iter_mut().zip(self.table) {
            *entry = last.unwrap_or(*entry);
        }
        state.previous = self.previous;
        let run = if self.all_equal { state.run } else { 0 };
        state.run = (run + self.equal) % LONGEST_RUN;
    }
}

/// Encodes pixels after others that left this state. The run at the end is left
/// in the state. Nothing if some sample needs 16 bits.
fn encode_part<T: Sample, const C: usize>(pixels: &[[T; C]], state: &mut State) -> Option<Chunks> {
    let mut data = Vec::new();
    let mut opaque = true;
    let State {
        mut table,
        mut previous,
        mut run,
    } = state.clone();
    for block in pixels.chunks(BLOCK) {
        // A chunk for each pixel, and the run before the first.
        let mut buffer = [0_u8; 5 * BLOCK + 1];
        let mut length = 0_usize;
        for pixel in block {
            let wide = rgba(pixel);
            if !wide.iter().all(|v| v.fits_8_bits()) {
                return None;
            }
            let color = wide.map(Sample::high);
            if color == previous {
                run += 1;
                if run == LONGEST_RUN {
                    buffer[length] = run_chunk(run);
                    length += 1;
                    run = 0;
                }
                continue;
            }
            if run > 0 {
                buffer[length] = run_chunk(run);
                length += 1;
                run = 0;
            }
            let [r, g, b, a] = color;
            opaque &= a == u8::MAX;
            let position = position(color);
            let value = u32::from_le_bytes(color);
            let entry = &mut table[usize::from(position)];
            let output = &mut buffer[length..length + 5];
            length += if *entry == value {
                output[0] = INDEX | position;
                1
            } else {
                *entry = value;
                if a == previous[3] {
                    // The differences from their lowest value, modulo 256.
                    let [dr, dg, db] = [0, 1, 2].map(|i| color[i].wrapping_sub(previous[i]));
                    let diff = [dr, dg, db].map(|d| d.wrapping_add(2));
                    let green = dg.wrapping_add(32);
                    let red = dr.wrapping_sub(dg).wrapping_add(8);
                    let blue = db.wrapping_sub(dg).wrapping_add(8);
                    if diff[0] | diff[1] | diff[2] < 4 {
                        output[0] = DIFF | diff[0] << 4_u32 | diff[1] << 2_u32 | diff[2];
                        1
                    } else if green < 64 && red | blue < 16 {
                        output[0] = LUMA | green;
                        output[1] = red << 4_u32 | blue;
                        2
                    } else {
                        output[..4].copy_from_slice(&[RGB, r, g, b]);
                        4
                    }
                } else {
                    output.copy_from_slice(&[RGBA, r, g, b, a]);
                    5
                }
            };
            previous = color;
        }
        data.extend_from_slice(&buffer[..length]);
    }
    *state = State {
        table,
        previous,
        run,
    };
    Some(Chunks { data, opaque })
}

#[inline]
fn run_chunk(length: usize) -> u8 {
    RUN | u8::try_from(length - 1).expect("at most 62")
}

/// The position of a color in the table, below 64.
#[inline]
fn position([r, g, b, a]: [u8; 4]) -> u8 {
    // Modulo 256, of which 64 is a divisor.
    let sum = r.wrapping_mul(3).wrapping_add(g.wrapping_mul(5));
    let sum = sum
        .wrapping_add(b.wrapping_mul(7))
        .wrapping_add(a.wrapping_mul(11));
    sum % 64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs of every length, colors that come back, and some that share a
    /// position.
    fn sample(count: usize, longest_run: u32) -> Vec<[u8; 4]> {
        let mut state = 5_u32;
        let mut random = |limit: u32| {
            state = state.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
            ((state >> 16_u32) * limit) >> 16_u32
        };
        // It starts with the color that the decoder assumes.
        let mut pixels = vec![START.previous; 100];
        while pixels.len() < count {
            let shade = u8::try_from(random(90)).unwrap();
            let alpha = if random(9) == 0 { 0 } else { u8::MAX };
            let length = random(longest_run) as usize + 1;
            pixels.extend(std::iter::repeat_n([shade, shade / 2, 64, alpha], length));
        }
        pixels.truncate(count);
        pixels
    }

    #[test]
    fn parts_give_the_same_chunks() {
        for longest_run in [1, 3, 150, 1000] {
            let pixels = sample(3000, longest_run);
            let one = encode_parts(&pixels, &[]).unwrap();
            for size in [1, 2, 3, 61, 62, 63, 64, 100, 500, 2999] {
                let parts: Vec<Range<usize>> = (0..pixels.len())
                    .step_by(size)
                    .map(|start| start..(start + size).min(pixels.len()))
                    .collect();
                let many = encode_parts(&pixels, &parts).unwrap();
                assert!(many.data == one.data, "{longest_run}, {size}");
                assert_eq!(many.opaque, one.opaque);
            }
        }
    }

    #[test]
    fn the_state_after_a_part_is_found_without_encoding_it() {
        for longest_run in [1, 150, 1000] {
            let pixels = sample(3000, longest_run);
            let mut state = START;
            for start in (0..3000).step_by(250) {
                let part = start..start + 250;
                let mut found = state.clone();
                End::new(&pixels, part.clone()).apply(&mut found);
                encode_part(&pixels[part], &mut state).unwrap();
                assert_eq!(found, state);
            }
        }
    }

    #[test]
    fn every_part_checks_its_samples() {
        let mut pixels = vec![[257_u16, 514]; 300];
        let parts = [0..100, 100..200, 200..300_usize];
        assert!(!encode_parts(&pixels, &parts).unwrap().opaque);
        for place in [0, 150, 299_usize] {
            pixels[place][1] = 515;
            assert!(encode_parts(&pixels, &parts).is_none());
            pixels[place][1] = 514;
        }
    }
}

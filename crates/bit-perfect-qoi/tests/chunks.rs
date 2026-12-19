// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The choice of each chunk, and the length of the whole sequence.

#![allow(clippy::default_numeric_fallback)]

mod common;

use bit_perfect_conformance::qoi_chunks::{self, Chunk, Pixel, State};
use common::{encode, row};

fn chunks(pixels: &[Pixel]) -> Vec<Chunk> {
    qoi_chunks::read(&encode(&row(pixels))).unwrap().chunks
}

#[test]
fn differences() {
    // Near 0, in the middle, and across 255.
    for start in [[100, 100, 100, 255], [1, 254, 0, 255], [255, 0, 128, 9]] {
        for dg in [-34_i8, -33, -32, -10, -3, -2, 0, 1, 2, 31, 32] {
            for dr in [-9_i8, -8, -2, -1, 0, 1, 2, 7, 8] {
                for db in [-9_i8, -8, -2, 0, 1, 2, 7, 8] {
                    let [r, g, b, a]: Pixel = start;
                    let color = [
                        r.wrapping_add_signed(dg + dr),
                        g.wrapping_add_signed(dg),
                        b.wrapping_add_signed(dg + db),
                        a,
                    ];
                    let expected = if (dr, dg, db) == (0, 0, 0) {
                        Chunk::Run(1)
                    } else if [dg + dr, dg, dg + db].iter().all(|d| (-2..=1).contains(d)) {
                        Chunk::Diff(dg + dr, dg, dg + db)
                    } else if (-32..=31).contains(&dg)
                        && (-8..=7).contains(&dr)
                        && (-8..=7).contains(&db)
                    {
                        Chunk::Luma(dg, dr, db)
                    } else {
                        Chunk::Rgb(color[0], color[1], color[2])
                    };
                    assert_eq!(chunks(&[start, color])[1], expected);
                }
            }
        }
    }
}

#[test]
fn a_change_of_alpha_needs_the_whole_color() {
    let (a, b) = ([5, 6, 7, 8], [5, 6, 7, 9]);
    assert_eq!(
        chunks(&[a, b, a]),
        [
            Chunk::Rgba(a),
            Chunk::Rgba(b),
            Chunk::Index(qoi_chunks::position(a))
        ]
    );
}

#[test]
fn runs() {
    let color = [10, 20, 30, 255];
    for (length, expected) in [
        (1, &[1][..]),
        (61, &[61]),
        (62, &[62]),
        (63, &[62, 1]),
        (124, &[62, 62]),
        (125, &[62, 62, 1]),
        (511, &[62, 62, 62, 62, 62, 62, 62, 62, 15]),
        (5000, &[&[62; 80][..], &[40]].concat()),
    ] {
        let mut pixels = vec![color; length + 1];
        let expected: Vec<Chunk> = expected.iter().map(|&n| Chunk::Run(n)).collect();
        assert_eq!(chunks(&pixels)[1..], expected, "{length} at the end");
        pixels.push([200, 20, 30, 255]);
        let before_last = chunks(&pixels);
        assert_eq!(before_last[1..before_last.len() - 1], expected);
        // From the first pixel.
        let black = vec![[0, 0, 0, 255]; length];
        assert_eq!(chunks(&black), expected);
    }
}

#[test]
fn colors_with_the_same_position() {
    let (a, b) = ([64, 0, 0, 255], [128, 0, 0, 255]);
    let position = qoi_chunks::position(a);
    assert_eq!(qoi_chunks::position(b), position);
    let other = [9, 9, 9, 255];
    let [a_chunk, b_chunk, other_chunk] = [a, b, other].map(|[r, g, b, _]| Chunk::Rgb(r, g, b));
    let other_index = Chunk::Index(qoi_chunks::position(other));
    assert_eq!(
        chunks(&[a, other, a, b, other, a]),
        [
            a_chunk,
            other_chunk,
            Chunk::Index(position),
            b_chunk,
            other_index,
            a_chunk
        ]
    );
}

#[test]
fn black_from_the_beginning_is_not_in_the_table() {
    let (black, other) = ([0, 0, 0, 255], [200, 100, 50, 255]);
    let position = qoi_chunks::position(black);
    // `encode` checks that both decoders agree.
    let chunks = chunks(&[black, black, other, black, other, black]);
    assert_eq!(chunks[2], Chunk::Rgb(0, 0, 0));
    assert_eq!(chunks[4], Chunk::Index(position));
}

#[test]
fn transparent_black_is_in_the_table() {
    let clear = [0; 4];
    assert_eq!(chunks(&[clear, clear]), [Chunk::Index(0), Chunk::Run(1)]);
}

/// The least bytes for these pixels, trying every chunk that gives the next
/// ones.
fn shortest(state: &State, pixels: &[Pixel]) -> usize {
    let Some(&next) = pixels.first() else {
        return 0;
    };
    let [r, g, b, _] = next;
    let difference = |i: usize| next[i].wrapping_sub(state.pixel[i]).cast_signed();
    let [dr, dg, db] = [0, 1, 2].map(difference);
    let mut tried = vec![Chunk::Rgb(r, g, b), Chunk::Rgba(next)];
    tried.extend((0..64).map(Chunk::Index));
    if [dr, dg, db].iter().all(|d| (-2..=1).contains(d)) {
        tried.push(Chunk::Diff(dr, dg, db));
    }
    let (lr, lb) = (dr.wrapping_sub(dg), db.wrapping_sub(dg));
    if (-32..=31).contains(&dg) && (-8..=7).contains(&lr) && (-8..=7).contains(&lb) {
        tried.push(Chunk::Luma(dg, lr, lb));
    }
    let same = pixels.iter().take_while(|&&p| p == state.pixel).count();
    tried.extend((1..=same.min(62)).map(|n| Chunk::Run(u8::try_from(n).unwrap())));
    let mut best = usize::MAX;
    for chunk in tried {
        let mut state = state.clone();
        if let Ok(count) = state.apply(chunk)
            && state.pixel == next
        {
            best = best.min(chunk.size() + shortest(&state, &pixels[count..]));
        }
    }
    best
}

#[test]
fn no_sequence_is_shorter_unless_the_image_starts_with_black() {
    // Few colors, so that they come back: near each other, far, with the
    // same position, transparent.
    let colors = [
        [0, 0, 0, 255],
        [0, 0, 0, 0],
        [1, 1, 0, 255],
        [10, 12, 11, 255],
        [64, 0, 0, 255],
        [128, 0, 0, 255],
        [64, 0, 0, 0],
    ];
    let mut state = 1_u32;
    for _ in 0..400 {
        let pixels: Vec<Pixel> = (0..7)
            .map(|_| {
                state = state.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
                colors[(state >> 16) as usize % colors.len()]
            })
            .collect();
        let file = encode(&row(&pixels));
        let size = qoi_chunks::read(&file).unwrap().payload.len();
        let least = shortest(&State::default(), &pixels);
        // A difference of zero instead of the first run would put black in the
        // table, but the reference does not use it.
        let margin = if pixels[0] == colors[0] { 4 } else { 0 };
        assert!(
            (least..=least + margin).contains(&size),
            "{size}, not {least}: {pixels:?}"
        );
    }
}

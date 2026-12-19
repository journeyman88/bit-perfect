// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The transforms that come before the compression of an image.

use bit_perfect_core::primitives::bits::{BitWriter, Bits};
use bit_perfect_core::primitives::parallel;

use crate::image::details;
use crate::palette::{index_image, packing};
use crate::predictor::{self, Prediction};
use crate::shift::{self, Coloring};
use crate::source::{Argb, OPAQUE, subtract};

/// The transforms of an image without a palette, in the order in which they
/// are applied. For an image of indices only the prediction has a meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chain {
    pub subtract_green: bool,
    pub prediction: Option<Prediction>,
    pub coloring: Option<Coloring>,
}

/// An image ready to be compressed.
pub struct Transformed {
    /// The description of the transforms.
    pub header: Bits,
    pub pixels: Vec<Argb>,
    pub width: u32,
}

/// A color table and the pixels as positions in some set of colors.
pub struct Indexed<'a> {
    /// In the order of the table, red, green, blue and alpha.
    pub table: Vec<[u8; 4]>,
    pub positions: &'a [u8],
    /// The index of each position.
    pub indices: Vec<u8>,
}

impl Indexed<'_> {
    pub fn transform(
        &self,
        width: u32,
        prediction: Option<Prediction>,
        single_thread: bool,
    ) -> Transformed {
        let mut writer = BitWriter::new();
        writer.write(0b111, 3);
        let count = u32::try_from(self.table.len()).expect("at most 256");
        writer.write(count - 1, 8);
        let mut last = 0;
        let differences: Vec<Argb> = self
            .table
            .iter()
            .map(|&[r, g, b, a]| {
                let color = Argb::from_be_bytes([a, r, g, b]);
                let difference = subtract(color, last);
                last = color;
                difference
            })
            .collect();
        writer.write_bits(&details(&differences, count, single_thread));
        let packing = packing(self.table.len());
        let pixels = index_image(
            self.positions,
            &self.indices,
            width as usize,
            packing,
            single_thread,
        );
        let chain = Chain {
            subtract_green: false,
            prediction,
            coloring: None,
        };
        chain.apply_after(writer, pixels, width.div_ceil(1 << packing), single_thread)
    }
}

impl Chain {
    pub fn apply(self, pixels: &[Argb], width: u32, single_thread: bool) -> Transformed {
        self.apply_after(BitWriter::new(), pixels.to_vec(), width, single_thread)
    }

    fn apply_after(
        self,
        mut writer: BitWriter,
        mut pixels: Vec<Argb>,
        width: u32,
        single_thread: bool,
    ) -> Transformed {
        let size = width as usize;
        if self.subtract_green {
            writer.write(0b101, 3);
            pixels = subtract_green(&pixels, single_thread);
        }
        if let Some(prediction) = self.prediction {
            let bits = prediction.bits;
            let modes = predictor::choose(&pixels, size, prediction, single_thread);
            pixels = predictor::apply(&pixels, size, bits, &modes, single_thread);
            let image: Vec<Argb> = modes
                .iter()
                .map(|&mode| OPAQUE | Argb::from(mode) << 8_u32)
                .collect();
            writer.write(0b001, 3);
            writer.write(bits - 2, 3);
            writer.write_bits(&details(&image, width.div_ceil(1 << bits), single_thread));
        }
        if let Some(coloring) = self.coloring {
            let bits = coloring.bits;
            let multipliers = shift::choose(&pixels, size, coloring, single_thread);
            pixels = shift::apply(&pixels, size, bits, &multipliers, single_thread);
            let image: Vec<Argb> = multipliers.iter().map(|m| m.pixel()).collect();
            writer.write(0b011, 3);
            writer.write(bits - 2, 3);
            writer.write_bits(&details(&image, width.div_ceil(1 << bits), single_thread));
        }
        writer.write(0, 1);
        Transformed {
            header: writer.into_bits(),
            pixels,
            width,
        }
    }
}

fn subtract_green(pixels: &[Argb], single_thread: bool) -> Vec<Argb> {
    let parts: Vec<&[Argb]> = pixels.chunks(1 << 16).collect();
    parallel::map(&parts, single_thread, |part| {
        part.iter()
            .map(|&pixel| {
                let green = pixel >> 8_u32 & 0xff;
                subtract(pixel, green << 16_u32 | green)
            })
            .collect::<Vec<Argb>>()
    })
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Work;
    use crate::matcher::Search;
    use crate::testing::{argb, decode, mixed};
    use bit_perfect_conformance::vp8l;

    const WORK: Work = Work {
        search: Search {
            nearby: 2,
            depth: 2,
            nice: 8,
        },
        caches: &[0],
        passes: 0,
        areas: None,
        thorough: false,
    };
    const ALL: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
    const EACH: [&[u8]; 14] = [
        &[0],
        &[1],
        &[2],
        &[3],
        &[4],
        &[5],
        &[6],
        &[7],
        &[8],
        &[9],
        &[10],
        &[11],
        &[12],
        &[13],
    ];
    const NONE: Chain = Chain {
        subtract_green: false,
        prediction: None,
        coloring: None,
    };

    fn chains() -> Vec<Chain> {
        let mut chains = vec![NONE];
        for (bits, modes) in EACH.iter().map(|&m| (2, m)).chain([(2, ALL), (3, ALL)]) {
            chains.push(Chain {
                prediction: Some(Prediction { bits, modes }),
                ..NONE
            });
        }
        for (bits, precision) in [(2, 1), (4, 2), (9, 32)] {
            chains.push(Chain {
                coloring: Some(Coloring { bits, precision }),
                ..NONE
            });
        }
        let mut all = chains.clone();
        for chain in chains {
            all.push(Chain {
                subtract_green: true,
                ..chain
            });
        }
        all.push(Chain {
            subtract_green: true,
            prediction: Some(Prediction {
                bits: 2,
                modes: ALL,
            }),
            coloring: Some(Coloring {
                bits: 3,
                precision: 1,
            }),
        });
        all
    }

    #[test]
    fn decoders_undo_the_transforms() {
        for (width, height) in [
            (1, 1),
            (1, 9),
            (9, 1),
            (2, 2),
            (3, 5),
            (4, 4),
            (5, 3),
            (7, 8),
            (8, 7),
            (9, 17),
            (33, 18),
        ] {
            let pixels = mixed(width, height);
            for chain in chains() {
                let transformed = chain.apply(&pixels, width, false);
                let decoded = decode(&transformed, width, height, &WORK);
                assert!(argb(&decoded) == pixels, "{width}x{height} {chain:?}");
            }
        }
    }

    #[test]
    fn decoders_expand_the_indices() {
        for count in [1, 2, 3, 4, 5, 16, 17, 255, 256_usize] {
            let table: Vec<[u8; 4]> = (0_u8..=255)
                .take(count)
                .map(|v| [v.wrapping_mul(37), v, 255 - v, v | 0x80])
                .collect();
            for width in [1, 2, 3, 4, 7, 8, 9, 40_u32] {
                let height = 600 / width;
                let positions: Vec<u8> = (0..(width * height) as usize)
                    .map(|i| u8::try_from((i * i / 5 + i) % count).unwrap())
                    .collect();
                let indexed = Indexed {
                    table: table.clone(),
                    positions: &positions,
                    indices: (0_u8..=u8::MAX).collect(),
                };
                let prediction = Prediction {
                    bits: 2,
                    modes: ALL,
                };
                for prediction in [None, Some(prediction)] {
                    let transformed = indexed.transform(width, prediction, false);
                    let decoded = decode(&transformed, width, height, &WORK);
                    assert_eq!(decoded.palette(), Some(table.as_slice()));
                    let expected = positions.iter().map(|&p| table[usize::from(p)]);
                    assert!(decoded.pixels.iter().copied().eq(expected));
                }
            }
        }
    }

    #[test]
    fn threads_do_not_change_the_choices() {
        let pixels = mixed(301, 270);
        for chain in chains() {
            let one = chain.apply(&pixels, 301, true);
            let many = chain.apply(&pixels, 301, false);
            assert!(one.header == many.header && one.pixels == many.pixels);
        }
    }

    #[test]
    fn the_best_mode_is_found() {
        // Each row repeats the one above: only modes 2 and 3 leave nothing in
        // some blocks, and a gradient along the rows excludes the third.
        let pixels: Vec<Argb> = (0..64 * 64_u32)
            .map(|i| OPAQUE | ((i % 64 * 1237) % 65536))
            .collect();
        let chain = Chain {
            prediction: Some(Prediction {
                bits: 4,
                modes: ALL,
            }),
            ..NONE
        };
        let transformed = chain.apply(&pixels, 64, false);
        let decoded = decode(&transformed, 64, 64, &WORK);
        let [vp8l::Transform::Predictor { modes, .. }] = &decoded.transforms[..] else {
            panic!("{:?}", decoded.transforms);
        };
        assert!(modes[4..].iter().all(|&mode| mode == 2), "{modes:?}");
    }
}

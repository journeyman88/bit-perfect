// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The choice of the transforms.

use bit_perfect_core::primitives::bits::BitWriter;
use bit_perfect_core::primitives::parallel;
use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, ImageView, Palette, PayloadColor, PayloadLayout,
};

use crate::image::{Work, main_image};
use crate::level::Level;
use crate::predictor::Prediction;
use crate::source::Source;
use crate::transform::{Chain, Indexed, Transformed};
use bit_perfect_core::primitives::order::indices;

/// Up to so many pixels, every candidate is compressed at the requested
/// effort: trials say little about small images, and save little.
const SMALL_IMAGE: usize = 1 << 14;
/// How many pixels may be compressed at once, counted for every candidate.
/// Only for memory: the result does not depend on it.
const PIXELS_AT_ONCE: usize = 1 << 25;

/// How to transform the image. The pixels are made when they are needed.
#[derive(Clone, Copy)]
enum Candidate<'a> {
    Direct(Chain),
    Table(&'a Indexed<'a>, Option<Prediction>),
}

impl Candidate<'_> {
    fn transform(self, source: &Source, single_thread: bool) -> Transformed {
        match self {
            Self::Direct(chain) => chain.apply(&source.pixels, source.width, single_thread),
            Self::Table(table, prediction) => {
                table.transform(source.width, prediction, single_thread)
            }
        }
    }
}

/// Encodes an image in the best way among those tried.
pub fn encode(
    image: ImageView<'_>,
    source: &Source,
    palette: Option<&Palette>,
    options: &EncodeOptions,
) -> Result<EncodedPayload, EncodeError> {
    let single_thread = options.single_thread;
    let level = Level::new(options.effort, options.preset);
    let positions;
    let mut tables: Vec<Indexed<'_>> = Vec::new();
    if let Some(palette) = palette {
        positions = palette.indices(image)?;
        tables.push(Indexed {
            table: palette.colors().to_vec(),
            positions: &positions,
            indices: (0_u8..=u8::MAX).collect(),
        });
    } else if let Some(colors) = &source.colors {
        positions = colors.positions(image, single_thread);
        for &order in level.orders {
            let indices = indices(colors, order, &positions, source.width as usize);
            let mut table = colors.colors().to_vec();
            for (&color, &index) in colors.colors().iter().zip(&indices) {
                table[usize::from(index)] = color;
            }
            if tables.iter().all(|other| other.table != table) {
                tables.push(Indexed {
                    table,
                    positions: &positions,
                    indices,
                });
            }
        }
    }
    let mut candidates: Vec<Candidate<'_>> = tables
        .iter()
        .flat_map(|table| level.indexed.iter().map(|&p| Candidate::Table(table, p)))
        .collect();
    if palette.is_none() && (tables.is_empty() || level.direct_too) {
        candidates.extend(level.direct.iter().map(|&chain| Candidate::Direct(chain)));
    }

    if candidates.len() > level.finalists && source.pixels.len() > SMALL_IMAGE {
        candidates = trial(source, &candidates, &level, single_thread);
    }
    let data = compress_all(source, &candidates, &level.work, single_thread, |data| data)
        .into_iter()
        // Of several with the same size, the first.
        .min_by_key(Vec::len)
        .expect("there is always a candidate");
    Ok(EncodedPayload {
        data,
        layout: PayloadLayout {
            width: source.width,
            height: source.height,
            bit_depth: 8,
            color: if source.opaque {
                PayloadColor::Rgb { transparent: None }
            } else {
                PayloadColor::Rgba
            },
        },
    })
}

/// What `keep` takes from the payload of each candidate.
fn compress_all<T: Send>(
    source: &Source,
    candidates: &[Candidate<'_>],
    work: &Work,
    single_thread: bool,
    keep: impl Fn(Vec<u8>) -> T + Sync,
) -> Vec<T> {
    let at_once = (PIXELS_AT_ONCE / source.pixels.len()).max(1);
    let mut kept = Vec::with_capacity(candidates.len());
    for candidates in candidates.chunks(at_once) {
        kept.extend(parallel::map(candidates, single_thread, |candidate| {
            let transformed = candidate.transform(source, single_thread);
            let mut writer = BitWriter::new();
            writer.write(0x2f, 8);
            writer.write(source.width - 1, 14);
            writer.write(source.height - 1, 14);
            writer.write(u32::from(!source.opaque), 1);
            writer.write(0, 3);
            writer.write_bits(&transformed.header);
            writer.write_bits(&main_image(
                &transformed.pixels,
                transformed.width,
                work,
                single_thread,
            ));
            keep(writer.into_bytes())
        }));
    }
    kept
}

/// Keeps the candidates that are smallest with little work, in their order.
fn trial<'a>(
    source: &Source,
    candidates: &[Candidate<'a>],
    level: &Level,
    single_thread: bool,
) -> Vec<Candidate<'a>> {
    let sizes = compress_all(source, candidates, &level.trial, single_thread, |data| {
        data.len()
    });
    let mut ranking: Vec<(usize, usize)> = sizes.into_iter().zip(0..).collect();
    ranking.sort_unstable();
    ranking.truncate(level.finalists);
    ranking.sort_unstable_by_key(|&(_, place)| place);
    ranking
        .iter()
        .map(|&(_, place)| candidates[place])
        .collect()
}

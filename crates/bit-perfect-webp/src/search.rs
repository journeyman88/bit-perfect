// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The choice of the transforms.

use std::sync::Arc;

use bit_perfect_core::primitives::bits::BitWriter;
use bit_perfect_core::primitives::order::indices;
use bit_perfect_core::primitives::parallel;
use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, ImageView, Palette, PayloadColor, PayloadLayout,
};

use crate::image::{Work, main_image};
use crate::level::Level;
use crate::source::Source;
use crate::transform::{Candidate, Chain, Choices, Indexed};

/// Up to so many pixels, every candidate is compressed at the requested
/// effort: trials say little about small images, and save little.
const SMALL_IMAGE: usize = 1 << 14;
/// How many pixels may be compressed at once, counted for every candidate.
/// Only for memory: the result does not depend on it.
const PIXELS_AT_ONCE: usize = 1 << 25;

/// A candidate with its choices made.
type Plan<'a> = (Candidate<'a>, Choices);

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
    let candidate = |table, chain| Candidate {
        pixels: &source.pixels,
        width: source.width,
        table,
        chain,
    };
    let mut candidates: Vec<Candidate<'_>> = Vec::new();
    for table in &tables {
        candidates.extend(level.indexed.iter().map(|&prediction| {
            let chain = Chain {
                subtract_green: false,
                prediction,
                coloring: None,
            };
            candidate(Some(table), chain)
        }));
    }
    if palette.is_none() && (tables.is_empty() || level.direct_too) {
        candidates.extend(level.direct.iter().map(|&chain| candidate(None, chain)));
    }

    let mut plans = choose(source, &candidates, single_thread);
    if plans.len() > level.finalists && source.pixels.len() > SMALL_IMAGE {
        plans = trial(source, &plans, &level, single_thread);
    }
    let data = compress_all(source, &plans, &level.work, single_thread, |data| data)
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

/// Applies `f`, which makes copies of the image, to every item.
fn map_copies<T: Sync, R: Send>(
    source: &Source,
    items: &[T],
    single_thread: bool,
    f: impl Fn(&T) -> R + Sync + Send,
) -> Vec<R> {
    let at_once = (PIXELS_AT_ONCE / source.pixels.len()).max(1);
    let mut results = Vec::with_capacity(items.len());
    for items in items.chunks(at_once) {
        results.extend(parallel::map(items, single_thread, &f));
    }
    results
}

/// Makes the choices of every candidate. Those that several candidates have in
/// common are made once, and they serve for the trial and for the last
/// compression.
fn choose<'a>(source: &Source, candidates: &[Candidate<'a>], single_thread: bool) -> Vec<Plan<'a>> {
    let modes = share(
        source,
        candidates,
        Candidate::same_modes,
        single_thread,
        |i| candidates[i].choose_modes(single_thread),
    );
    let same = Candidate::same_choices;
    let multipliers = share(source, candidates, same, single_thread, |i| {
        candidates[i].choose_multipliers(&modes[i], single_thread)
    });
    let choices = modes.into_iter().zip(multipliers);
    let choices = choices.map(|(modes, multipliers)| Choices { modes, multipliers });
    candidates.iter().copied().zip(choices).collect()
}

/// The result of `f` for the place of each candidate, computed only for the
/// first of those that are the same.
fn share<'a, T: Send + Sync>(
    source: &Source,
    candidates: &[Candidate<'a>],
    same: impl Fn(&Candidate<'a>, &Candidate<'a>) -> bool,
    single_thread: bool,
    f: impl Fn(usize) -> Vec<T> + Sync + Send,
) -> Vec<Arc<[T]>> {
    let mut firsts: Vec<usize> = Vec::new();
    let mut places = Vec::with_capacity(candidates.len());
    for (i, candidate) in candidates.iter().enumerate() {
        let known = firsts.iter().position(|&j| same(&candidates[j], candidate));
        places.push(known.unwrap_or(firsts.len()));
        if known.is_none() {
            firsts.push(i);
        }
    }
    let results = map_copies(source, &firsts, single_thread, |&i| Arc::from(f(i)));
    places.iter().map(|&p| Arc::clone(&results[p])).collect()
}

/// What `keep` takes from the payload of each candidate.
fn compress_all<T: Send>(
    source: &Source,
    plans: &[Plan<'_>],
    work: &Work,
    single_thread: bool,
    keep: impl Fn(Vec<u8>) -> T + Sync,
) -> Vec<T> {
    map_copies(source, plans, single_thread, |(candidate, choices)| {
        let transformed = candidate.transform(choices, single_thread);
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
    })
}

/// Keeps the candidates that are smallest with little work, in their order.
fn trial<'a>(
    source: &Source,
    plans: &[Plan<'a>],
    level: &Level,
    single_thread: bool,
) -> Vec<Plan<'a>> {
    let sizes = compress_all(source, plans, &level.trial, single_thread, |data| {
        data.len()
    });
    let mut ranking: Vec<(usize, usize)> = sizes.into_iter().zip(0..).collect();
    ranking.sort_unstable();
    ranking.truncate(level.finalists);
    ranking.sort_unstable_by_key(|&(_, place)| place);
    ranking
        .iter()
        .map(|&(_, place)| plans[place].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::mixed;
    use bit_perfect_core::{Effort, Preset};

    #[test]
    fn sharing_does_not_change_the_choices() {
        let (width, height) = (67, 45);
        let source = Source {
            width,
            height,
            pixels: mixed(width, height),
            opaque: false,
            gray: false,
            colors: None,
        };
        let positions: Vec<u8> = (0..width * height)
            .map(|i| (i * i / 5 + i).to_le_bytes()[0])
            .collect();
        let table = |flip: u8| Indexed {
            table: (0..=u8::MAX).map(|v| [v ^ flip, v, 0, u8::MAX]).collect(),
            positions: &positions,
            indices: (0..=u8::MAX).map(|v| v ^ flip).collect(),
        };
        let tables = [table(0), table(0x55)];
        for preset in [Preset::Generic, Preset::Photo, Preset::Graphics] {
            for effort in 0..=9_u8 {
                let level = Level::new(Effort::new(effort).unwrap(), preset);
                let mut candidates = Vec::new();
                let mut add = |table, chain| {
                    candidates.push(Candidate {
                        pixels: &source.pixels,
                        width,
                        table,
                        chain,
                    });
                };
                for table in &tables {
                    for &prediction in level.indexed {
                        let chain = Chain {
                            subtract_green: false,
                            prediction,
                            coloring: None,
                        };
                        add(Some(table), chain);
                    }
                }
                for &chain in level.direct {
                    add(None, chain);
                }
                let plans = choose(&source, &candidates, false);
                assert_eq!(plans.len(), candidates.len());
                for (candidate, (_, choices)) in candidates.iter().zip(plans) {
                    let modes = candidate.choose_modes(true);
                    let multipliers = candidate.choose_multipliers(&modes, true);
                    assert!(*choices.modes == *modes, "{:?}", candidate.chain);
                    assert!(
                        *choices.multipliers == *multipliers,
                        "{:?}",
                        candidate.chain
                    );
                }
            }
        }
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The choice of the form and of the filters.

use bit_perfect_core::deflate::{DeflateOptions, zlib};
use bit_perfect_core::primitives::parallel;
use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, ImageView, PayloadColor, PayloadLayout,
};

use crate::analysis::Analysis;
use crate::chunk::colors_size;
use crate::color::{PngColor, check_fits};
use crate::filter::{Filter, Rows};
use crate::form::{Allowed, Form, direct_rows, exact_forms, indexed_rows};
use crate::level::Level;
use crate::metadata;

/// Up to so many bytes in the rows, every candidate is compressed at the
/// requested effort: trials say little about small images, and save little.
const SMALL_IMAGE: usize = 64 << 10_u32;

/// A form with its rows.
struct Source {
    form: Form,
    rows: Rows,
}

/// A source with a filter for each row: all that is needed to compress it.
#[derive(Clone, PartialEq, Eq)]
struct Candidate {
    /// Position of the source.
    source: usize,
    filters: Vec<Filter>,
}

/// Encodes `image` in the best way among those tried.
pub fn encode(
    image: ImageView<'_>,
    color: &PngColor,
    allowed: Allowed,
    options: &EncodeOptions,
) -> Result<EncodedPayload, EncodeError> {
    let single_thread = options.single_thread;
    let level = Level::new(options.effort, options.preset);
    let sources = match color.imposed() {
        Some((stored, depth)) => {
            metadata::check_imposed(allowed, &stored)?;
            vec![imposed(image, color, stored, depth, single_thread)?]
        }
        None => automatic(image, allowed, &level, single_thread)?,
    };

    let candidates = candidates(&sources, &level, single_thread);
    let is_small = sources.iter().all(|s| s.rows.data.len() <= SMALL_IMAGE);
    let finalists = if candidates.len() > level.finalists && !is_small {
        trial(&sources, candidates, &level, single_thread)
    } else {
        candidates
    };
    let deflate = DeflateOptions::default()
        .with_effort(options.effort)
        .with_single_thread(single_thread);
    let streams = parallel::map(&finalists, single_thread, |candidate| {
        compress(&sources, candidate, &deflate)
    });
    let (_, source, data) = streams
        .into_iter()
        // Of several with the same size, the first.
        .min_by_key(|(size, ..)| *size)
        .expect("there is always a candidate");
    let form = &sources[source].form;
    Ok(EncodedPayload {
        data,
        layout: PayloadLayout {
            width: image.width(),
            height: image.height(),
            bit_depth: form.depth,
            color: form.color.clone(),
        },
    })
}

/// The size in the file, the position of the source and the stream.
fn compress(
    sources: &[Source],
    candidate: &Candidate,
    options: &DeflateOptions,
) -> (u64, usize, Vec<u8>) {
    let source = &sources[candidate.source];
    let filtered = source
        .rows
        .filtered(&candidate.filters, options.single_thread);
    let stream = zlib(&filtered, options);
    let size = stream.len() as u64 + colors_size(&source.form.color);
    (size, candidate.source, stream)
}

fn imposed(
    image: ImageView<'_>,
    color: &PngColor,
    stored: PayloadColor,
    depth: u8,
    single_thread: bool,
) -> Result<Source, EncodeError> {
    let rows = if let PngColor::Indexed(palette) = color {
        let same: Vec<u8> = (0_u8..=u8::MAX).collect();
        indexed_rows(image, &palette.indices(image)?, &same, depth, single_thread)?
    } else {
        check_fits(image, &stored, depth)?;
        direct_rows(image, &stored, depth, single_thread)?
    };
    let form = Form::direct(stored, depth);
    Ok(Source { form, rows })
}

fn automatic(
    image: ImageView<'_>,
    allowed: Allowed,
    level: &Level,
    single_thread: bool,
) -> Result<Vec<Source>, EncodeError> {
    let analysis = Analysis::new(image, single_thread);
    let pixels = u64::from(image.width()) * u64::from(image.height());
    let mut forms = exact_forms(&analysis, allowed, level.orders, pixels);
    if forms.is_empty() {
        return Err(metadata::profile_error(
            "a gray profile does not suit an image with colors",
        ));
    }
    forms.truncate(level.forms);
    let is_indexed = |form: &Form| matches!(form.color, PayloadColor::Indexed { .. });
    let positions = match &analysis.colors {
        Some(colors) if forms.iter().any(is_indexed) => colors.positions(image, single_thread),
        _ => Vec::new(),
    };
    forms
        .into_iter()
        .map(|form| {
            let rows = if is_indexed(&form) {
                indexed_rows(image, &positions, &form.indices, form.depth, single_thread)?
            } else {
                direct_rows(image, &form.color, form.depth, single_thread)?
            };
            Ok(Source { form, rows })
        })
        .collect()
}

/// Every source with each of its strategies, without repetitions.
fn candidates(sources: &[Source], level: &Level, single_thread: bool) -> Vec<Candidate> {
    let mut candidates: Vec<Candidate> = Vec::new();
    for (i, source) in sources.iter().enumerate() {
        let is_flat =
            source.form.depth < 8 || matches!(source.form.color, PayloadColor::Indexed { .. });
        let strategies = if is_flat { level.flat } else { level.direct };
        for filters in source.rows.choose(strategies, single_thread) {
            let candidate = Candidate { source: i, filters };
            if !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        }
    }
    candidates
}

/// Keeps the candidates that are smallest at a low effort, in their order.
fn trial(
    sources: &[Source],
    candidates: Vec<Candidate>,
    level: &Level,
    single_thread: bool,
) -> Vec<Candidate> {
    let options = DeflateOptions::default()
        .with_effort(level.trial)
        .with_single_thread(single_thread);
    let sizes = parallel::map(&candidates, single_thread, |candidate| {
        compress(sources, candidate, &options).0
    });
    let mut ranking: Vec<(u64, usize)> = sizes.into_iter().zip(0_usize..).collect();
    ranking.sort_unstable();
    ranking.truncate(level.finalists);
    ranking.sort_unstable_by_key(|&(_, position)| position);
    ranking
        .into_iter()
        .map(|(_, position)| candidates[position].clone())
        .collect()
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The choice of the form of the image.

use bit_perfect_core::primitives::metadata::{ProfileSpace, profile_error};
use bit_perfect_core::primitives::order;
use bit_perfect_core::{
    EncodeError, EncodeOptions, EncodedPayload, ImageView, Palette, PayloadColor, PayloadLayout,
};

use crate::codestream::{self, Components, can_split};
use crate::container;
use crate::level::Level;
use crate::source::{self, Analysis};

/// Encodes an image in the best way among those tried.
pub fn encode(
    image: ImageView<'_>,
    profile: Option<ProfileSpace>,
    palette: Option<&Palette>,
    options: &EncodeOptions,
) -> Result<EncodedPayload, EncodeError> {
    let single_thread = options.single_thread;
    let level = Level::new(options.effort, options.preset);
    let mut best: Option<(usize, EncodedPayload)> = None;
    let mut consider = |components: &Components, color: PayloadColor| {
        let layout = PayloadLayout {
            width: image.width(),
            height: image.height(),
            bit_depth: components.bit_depth,
            color,
        };
        let header = container::header(&layout, None).len();
        for &tiles in level.tiles {
            if tiles.is_some_and(|size| !can_split(layout.width, layout.height, size)) {
                continue;
            }
            let data = codestream::encode(components, tiles, &level.work, single_thread);
            let size = header + data.len();
            // Of several with the same size, the first.
            if best.as_ref().is_none_or(|(least, _)| size < *least) {
                let layout = layout.clone();
                best = Some((size, EncodedPayload { data, layout }));
            }
        }
    };

    if let Some(palette) = palette {
        if profile == Some(ProfileSpace::Gray) {
            return Err(profile_error("it is gray, and the palette has colors"));
        }
        let indices = palette.indices(image)?;
        let depth = source::index_depth(palette.colors().len());
        let palette = palette.colors().to_vec();
        consider(
            &source::indices(image, &indices, depth),
            PayloadColor::Indexed { palette },
        );
    } else {
        let analysis = source::analyze(image, single_thread);
        if profile == Some(ProfileSpace::Gray) && !analysis.gray {
            return Err(profile_error("it is gray, but the image has colors"));
        }
        let (color, depth) = direct_form(&analysis, profile);
        consider(
            &source::components(image, &color, depth, single_thread),
            color,
        );
        let colors = analysis
            .colors
            .filter(|_| profile != Some(ProfileSpace::Gray));
        if let Some(colors) = colors {
            let positions = colors.positions(image, single_thread);
            let depth = source::index_depth(colors.colors().len());
            let mut tried: Vec<Vec<u8>> = Vec::new();
            for &order in level.orders {
                let indices = order::indices(&colors, order, &positions, image.width() as usize);
                if tried.contains(&indices) {
                    continue;
                }
                let mut palette = colors.colors().to_vec();
                for (&color, &index) in colors.colors().iter().zip(&indices) {
                    palette[usize::from(index)] = color;
                }
                let image_indices: Vec<u8> =
                    positions.iter().map(|&p| indices[usize::from(p)]).collect();
                consider(
                    &source::indices(image, &image_indices, depth),
                    PayloadColor::Indexed { palette },
                );
                tried.push(indices);
            }
        }
    }
    let (_, payload) = best.expect("there is always a candidate");
    Ok(payload)
}

/// The form without a palette that has the fewest bits.
fn direct_form(analysis: &Analysis, profile: Option<ProfileSpace>) -> (PayloadColor, u8) {
    let gray = analysis.gray && profile != Some(ProfileSpace::Rgb);
    let color = match (gray, analysis.opaque) {
        (true, true) => PayloadColor::Gray { transparent: None },
        (true, false) => PayloadColor::GrayAlpha,
        (false, true) => PayloadColor::Rgb { transparent: None },
        (false, false) => PayloadColor::Rgba,
    };
    let depth = match color {
        PayloadColor::Gray { .. } => analysis.bit_depth,
        _ => analysis.bit_depth.max(8),
    };
    (color, depth)
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use crate::{ChannelLayout, EncodeError, ImageView, InputError, Samples};

/// The colors of an indexed image: from 1 to 256, red, green, blue and
/// straight alpha, 8 bits each.
///
/// The encoders that accept one store it whole and in this order, unused and
/// repeated colors included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    colors: Vec<[u8; 4]>,
}

impl Palette {
    /// # Errors
    ///
    /// If `colors` is empty or has more than 256 items.
    pub fn new(colors: impl Into<Vec<[u8; 4]>>) -> Result<Self, InputError> {
        let colors = colors.into();
        if colors.is_empty() || colors.len() > 256 {
            return Err(InputError::PaletteSize {
                colors: colors.len(),
            });
        }
        Ok(Self { colors })
    }

    #[must_use]
    pub fn colors(&self) -> &[[u8; 4]] {
        &self.colors
    }

    /// The index of every pixel of `image`, in row order. A repeated color
    /// gives its lowest index. Meant for the encoders.
    ///
    /// # Errors
    ///
    /// [`EncodeError::ColorNotInPalette`] if a pixel has no exactly equal
    /// color, alpha and the color of transparent pixels included.
    pub fn indices(&self, image: ImageView<'_>) -> Result<Vec<u8>, EncodeError> {
        let lookup = self.lookup();
        match image.samples() {
            Samples::U8(samples) => indices(&lookup, image, samples),
            Samples::U16(samples) => indices(&lookup, image, samples),
        }
    }

    /// The distinct colors, sorted, each with its lowest index.
    fn lookup(&self) -> Vec<([u8; 4], u8)> {
        let mut lookup: Vec<([u8; 4], u8)> =
            self.colors.iter().copied().zip(0_u8..=u8::MAX).collect();
        // Every item is different, because the indices are.
        lookup.sort_unstable();
        lookup.dedup_by_key(|(color, _)| *color);
        lookup
    }
}

trait Sample: Copy + Into<u16> {
    const BIT_DEPTH: u8;
    const MAX: Self;

    /// The 8-bit sample with exactly the same intensity.
    fn to_u8(self) -> Option<u8>;
}

impl Sample for u8 {
    const BIT_DEPTH: u8 = 8;
    const MAX: Self = Self::MAX;

    fn to_u8(self) -> Option<u8> {
        Some(self)
    }
}

impl Sample for u16 {
    const BIT_DEPTH: u8 = 16;
    const MAX: Self = Self::MAX;

    /// 8 bits extend to 16 by repeating the byte.
    fn to_u8(self) -> Option<u8> {
        let [high, low] = self.to_be_bytes();
        (high == low).then_some(high)
    }
}

fn indices<T: Sample>(
    lookup: &[([u8; 4], u8)],
    image: ImageView<'_>,
    samples: &[T],
) -> Result<Vec<u8>, EncodeError> {
    let channels = usize::from(image.layout().channels());
    let mut indices = Vec::with_capacity(samples.len() / channels);
    // Neighboring pixels are often equal.
    let mut last: Option<([u8; 4], u8)> = None;
    let mut pixels = samples.chunks_exact(channels);
    for y in 0..image.height() {
        for (x, pixel) in (0..image.width()).zip(&mut pixels) {
            let color = rgba(image.layout(), pixel);
            let found = color_to_u8(color).and_then(|key| match last {
                Some((last_key, index)) if last_key == key => Some((key, index)),
                _ => lookup
                    .binary_search_by_key(&key, |(color, _)| *color)
                    .ok()
                    .map(|i| lookup[i]),
            });
            let Some((_, index)) = found else {
                return Err(EncodeError::ColorNotInPalette {
                    color: color.map(Into::into),
                    bit_depth: T::BIT_DEPTH,
                    x,
                    y,
                });
            };
            last = found;
            indices.push(index);
        }
    }
    Ok(indices)
}

fn rgba<T: Sample>(layout: ChannelLayout, pixel: &[T]) -> [T; 4] {
    match layout {
        ChannelLayout::Gray => [pixel[0], pixel[0], pixel[0], T::MAX],
        ChannelLayout::GrayAlpha => [pixel[0], pixel[0], pixel[0], pixel[1]],
        ChannelLayout::Rgb => [pixel[0], pixel[1], pixel[2], T::MAX],
        ChannelLayout::Rgba => [pixel[0], pixel[1], pixel[2], pixel[3]],
    }
}

fn color_to_u8<T: Sample>([r, g, b, a]: [T; 4]) -> Option<[u8; 4]> {
    Some([r.to_u8()?, g.to_u8()?, b.to_u8()?, a.to_u8()?])
}

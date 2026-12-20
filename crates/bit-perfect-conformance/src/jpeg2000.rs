// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The decoder of the crate `jpeg2000-decoder`, which is not derived from
//! OpenJPEG, and the form in which decoded images are compared.

use bit_perfect_core::ChannelLayout;
use jpeg2000_decoder::{ChannelType, DecodeOptions, TypedImage, TypedSamples};

use crate::images::{Image, SampleBuf};

/// Components as a decoder gives them, with the palette applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planes {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub components: Vec<Vec<u16>>,
    /// Which components are declared as straight alpha.
    pub alpha: Vec<bool>,
}

impl Planes {
    /// The image, if the last component is alpha when their number is even
    /// and there is no other alpha.
    pub fn into_image(self) -> Result<Image, String> {
        let layout = match self.components.len() {
            1 => ChannelLayout::Gray,
            2 => ChannelLayout::GrayAlpha,
            3 => ChannelLayout::Rgb,
            4 => ChannelLayout::Rgba,
            n => return Err(format!("{n} components")),
        };
        let last = self.components.len() - 1;
        let expected = |i: usize| layout.has_alpha() && i == last;
        if (0..=last).any(|i| self.alpha[i] != expected(i)) {
            return Err(format!("alpha is {:?}", self.alpha));
        }
        let count = self.width as usize * self.height as usize;
        if self.components.iter().any(|c| c.len() != count) {
            return Err("wrong number of samples".into());
        }
        let interleaved = (0..count).flat_map(|i| self.components.iter().map(move |c| c[i]));
        let samples = match self.bit_depth {
            16 => SampleBuf::U16(interleaved.collect()),
            depth @ (1 | 2 | 4 | 8) => {
                let max = (1_u16 << depth) - 1;
                let samples: Result<Vec<u8>, _> =
                    interleaved.map(|v| u8::try_from(v * (255 / max))).collect();
                SampleBuf::U8(samples.map_err(|e| e.to_string())?)
            }
            depth => return Err(format!("{depth} bits")),
        };
        Ok(Image {
            width: self.width,
            height: self.height,
            layout,
            samples,
        })
    }

    /// Marks the last of two or four components as alpha: a codestream
    /// without container does not say it.
    pub fn assume_alpha(mut self) -> Self {
        let count = self.components.len();
        self.alpha = (1..=count)
            .map(|i| i == count && count.is_multiple_of(2))
            .collect();
        self
    }
}

fn planes(image: &TypedImage) -> Result<Planes, String> {
    let components = image.components();
    let first = components.first().ok_or("no components")?.info();
    let mut planes = Planes {
        width: image.width(),
        height: image.height(),
        bit_depth: first.precision,
        components: Vec::new(),
        alpha: Vec::new(),
    };
    for component in components {
        if component.info().precision != first.precision {
            return Err("different bit depths".into());
        }
        let TypedSamples::Unsigned(samples) = component.samples() else {
            return Err("signed samples".into());
        };
        let samples: Result<Vec<u16>, _> = samples.iter().map(|&v| u16::try_from(v)).collect();
        planes.components.push(samples.map_err(|e| e.to_string())?);
        let definitions = component.channel_definitions();
        planes.alpha.push(
            definitions
                .iter()
                .any(|d| d.channel_type() == ChannelType::Opacity),
        );
    }
    Ok(planes)
}

/// Decodes a JP2 file and applies its palette.
pub fn decode(file: &[u8]) -> Result<Image, String> {
    let image = jpeg2000_decoder::decode_jp2(file, &DecodeOptions::default())
        .map_err(|e| format!("{e:?}"))?;
    planes(&image)?.into_image()
}

/// Decodes a codestream without container.
pub fn decode_codestream(data: &[u8]) -> Result<Planes, String> {
    let image = jpeg2000_decoder::decode_codestream(data, &DecodeOptions::default())
        .map_err(|e| format!("{e:?}"))?;
    Ok(planes(&image)?.assume_alpha())
}

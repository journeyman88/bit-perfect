// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Three decoders, and builders of images and files.

#![allow(dead_code, clippy::default_numeric_fallback)]

use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::j2k::{self, Decoded, Jp2};
use bit_perfect_conformance::{jpeg2000, openjpeg};
use bit_perfect_core::{
    ChannelLayout, EncodeError, EncodeOptions, EncodedPayload, ImageEncoder, Metadata, PayloadColor,
};
use bit_perfect_jpeg2000::Jpeg2000Encoder;

pub fn container(file: &[u8]) -> Jp2 {
    j2k::container(file).unwrap()
}

pub fn payload(file: &[u8]) -> Result<Vec<u8>, String> {
    Ok(j2k::container(file)?.codestream)
}

/// What the codestream contains, read by the strict decoder.
pub fn stream(file: &[u8]) -> Decoded {
    j2k::decode(&payload(file).unwrap()).unwrap()
}

pub fn palette(file: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    j2k::container(file)?.palette.ok_or("no palette".into())
}

/// The decoder written from the standard.
pub fn decode_strictly(file: &[u8]) -> Result<Image, String> {
    let jp2 = j2k::container(file)?;
    let mut planes = j2k::decode(&jp2.codestream)?.planes();
    if let Some(palette) = jp2.palette {
        let channels = if jp2.alpha { 4 } else { 3 };
        let indices = planes.components.remove(0);
        planes.components = (0..channels)
            .map(|c| {
                indices
                    .iter()
                    .map(|&i| palette[usize::from(i)][c].into())
                    .collect()
            })
            .collect();
        planes.bit_depth = 8;
    }
    let mut planes = planes.assume_alpha();
    if let Some(last) = planes.alpha.last_mut() {
        *last = jp2.alpha;
    }
    planes.into_image()
}

fn write_box(name: &[u8], content: &[u8]) -> Vec<u8> {
    let length = u32::try_from(content.len() + 8).unwrap();
    [&length.to_be_bytes()[..], name, content].concat()
}

/// A file written by other code than the encoder's, from the layout alone.
pub fn wrap(payload: &EncodedPayload) -> Vec<u8> {
    let layout = &payload.layout;
    let channels = |colors: u8, alpha: bool| (colors, alpha);
    let (components, (colors, alpha)) = match &layout.color {
        PayloadColor::Gray { .. } => (1, channels(1, false)),
        PayloadColor::GrayAlpha => (2, channels(1, true)),
        PayloadColor::Rgb { .. } => (3, channels(3, false)),
        PayloadColor::Rgba => (4, channels(3, true)),
        PayloadColor::Indexed { palette } => (1, (3, palette.iter().any(|c| c[3] < 255))),
    };
    let mut ihdr = layout.height.to_be_bytes().to_vec();
    ihdr.extend(layout.width.to_be_bytes());
    ihdr.extend([0, components, layout.bit_depth - 1, 7, 0, 0]);
    let space = if colors == 1 { 17 } else { 16 };
    let mut header = write_box(b"ihdr", &ihdr);
    header.extend(write_box(b"colr", &[1, 0, 0, 0, 0, 0, space]));
    let count = colors + u8::from(alpha);
    if let PayloadColor::Indexed { palette } = &layout.color {
        let mut pclr = u16::try_from(palette.len()).unwrap().to_be_bytes().to_vec();
        pclr.push(count);
        pclr.extend(vec![7; count.into()]);
        pclr.extend(palette.iter().flat_map(|c| &c[..count.into()]));
        header.extend(write_box(b"pclr", &pclr));
        let cmap: Vec<u8> = (0..count).flat_map(|c| [0, 0, 1, c]).collect();
        header.extend(write_box(b"cmap", &cmap));
    }
    if alpha {
        let mut cdef = vec![0, count];
        cdef.extend((0..colors).flat_map(|c| [0, c, 0, 0, 0, c + 1]));
        cdef.extend([0, colors, 0, 1, 0, 0]);
        header.extend(write_box(b"cdef", &cdef));
    }
    [
        write_box(b"jP  ", b"\r\n\x87\n"),
        write_box(b"ftyp", b"jp2 \0\0\0\0jp2 "),
        write_box(b"jp2h", &header),
        write_box(b"jp2c", &payload.data),
    ]
    .concat()
}

pub fn assert_decodes_to(file: &[u8], image: &Image) {
    for (name, decoded) in [
        ("OpenJPEG", openjpeg::decode(file)),
        ("jpeg2000-decoder", jpeg2000::decode(file)),
        ("standard", decode_strictly(file)),
    ] {
        let decoded = decoded.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            (decoded.width, decoded.height),
            (image.width, image.height),
            "{name}"
        );
        assert!(decoded.rgba16() == image.rgba16(), "{name}: other pixels");
    }
}

pub fn byte(v: u32) -> u8 {
    u8::try_from(v % 256).unwrap()
}

/// A value that looks random, for each position.
pub fn noise(x: u32, y: u32) -> u32 {
    let mut v = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    for _ in 0..3 {
        v = (v ^ v >> 15).wrapping_mul(0x2c1b_3c6d);
    }
    v ^ v >> 16
}

fn positions(width: u32, height: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..height).flat_map(move |y| (0..width).map(move |x| (x, y)))
}

pub fn image(
    (width, height): (u32, u32),
    layout: ChannelLayout,
    color: impl Fn(u32, u32) -> Vec<u8>,
) -> Image {
    Image {
        width,
        height,
        layout,
        samples: SampleBuf::U8(
            positions(width, height)
                .flat_map(|(x, y)| color(x, y))
                .collect(),
        ),
    }
}

pub fn image16(
    (width, height): (u32, u32),
    layout: ChannelLayout,
    color: impl Fn(u32, u32) -> Vec<u16>,
) -> Image {
    Image {
        width,
        height,
        layout,
        samples: SampleBuf::U16(
            positions(width, height)
                .flat_map(|(x, y)| color(x, y))
                .collect(),
        ),
    }
}

/// Encodes and checks the pixels of the file.
pub fn encode_with(
    encoder: &Jpeg2000Encoder,
    image: &Image,
    metadata: &Metadata<'_>,
    options: &EncodeOptions,
) -> Result<Vec<u8>, EncodeError> {
    let file = encoder.encode(image.view(), metadata, options)?;
    assert_decodes_to(&file, image);
    Ok(file)
}

pub fn encode(image: &Image) -> Result<Vec<u8>, EncodeError> {
    let options = EncodeOptions::default();
    encode_with(
        &Jpeg2000Encoder::new(),
        image,
        &Metadata::default(),
        &options,
    )
}

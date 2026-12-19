// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Three decoders, and builders of images and files.

#![allow(dead_code, clippy::default_numeric_fallback)]

use std::io::Cursor;

use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::libwebp;
use bit_perfect_conformance::vp8l::{self, Decoded};
use bit_perfect_core::{ChannelLayout, EncodeError, EncodeOptions, ImageEncoder, Metadata};
use bit_perfect_webp::WebpEncoder;

pub fn names(file: &[u8]) -> Vec<String> {
    let chunks = vp8l::chunks(file).unwrap();
    chunks.into_iter().map(|(name, _)| name).collect()
}

/// The content of the only chunk with this name.
pub fn chunk(file: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let chunks = vp8l::chunks(file)?;
    let mut found = chunks.into_iter().filter(|(n, _)| n == name);
    let (_, data) = found.next().ok_or_else(|| format!("no {name}"))?;
    if found.next().is_some() {
        return Err(format!("{name} is repeated"));
    }
    Ok(data.to_vec())
}

pub fn payload(file: &[u8]) -> Result<Vec<u8>, String> {
    chunk(file, "VP8L")
}

/// A file in the simple format, written by other code than the encoder's.
pub fn wrap(payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).unwrap();
    let padding = length % 2;
    let mut file = b"RIFF".to_vec();
    file.extend((length + padding + 12).to_le_bytes());
    file.extend(b"WEBPVP8L");
    file.extend(length.to_le_bytes());
    file.extend(payload);
    if padding == 1 {
        file.push(0);
    }
    file
}

/// What the stream contains, read by the decoder written from the RFC.
pub fn stream(file: &[u8]) -> Decoded {
    vp8l::decode(&payload(file).unwrap()).unwrap()
}

pub fn palette(file: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    let decoded = vp8l::decode(&payload(file)?)?;
    Ok(decoded.palette().ok_or("no palette")?.to_vec())
}

pub fn decode_from_rfc(file: &[u8]) -> Result<Image, String> {
    let decoded = vp8l::decode(&payload(file)?)?;
    Ok(Image {
        width: decoded.width,
        height: decoded.height,
        layout: ChannelLayout::Rgba,
        samples: SampleBuf::U8(decoded.pixels.concat()),
    })
}

pub fn image_webp(file: &[u8]) -> Result<image_webp::WebPDecoder<Cursor<&[u8]>>, String> {
    image_webp::WebPDecoder::new(Cursor::new(file)).map_err(|e| e.to_string())
}

pub fn decode_with_image_webp(file: &[u8]) -> Result<Image, String> {
    let mut decoder = image_webp(file)?;
    let (width, height) = decoder.dimensions();
    let mut data = vec![0; decoder.output_buffer_size().ok_or("too large")?];
    decoder.read_image(&mut data).map_err(|e| e.to_string())?;
    Ok(Image {
        width,
        height,
        layout: if decoder.has_alpha() {
            ChannelLayout::Rgba
        } else {
            ChannelLayout::Rgb
        },
        samples: SampleBuf::U8(data),
    })
}

pub fn assert_decodes_to(file: &[u8], image: &Image) {
    for (name, decoded) in [
        ("libwebp", libwebp::decode(file)),
        ("image-webp", decode_with_image_webp(file)),
        ("RFC", decode_from_rfc(file)),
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

pub fn image(
    (width, height): (u32, u32),
    layout: ChannelLayout,
    color: impl Fn(u32, u32) -> Vec<u8>,
) -> Image {
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Image {
        width,
        height,
        layout,
        samples: SampleBuf::U8(pixels.flat_map(|(x, y)| color(x, y)).collect()),
    }
}

pub fn rgba(width: u32, height: u32, color: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    image((width, height), ChannelLayout::Rgba, |x, y| {
        color(x, y).to_vec()
    })
}

/// Encodes and checks the pixels of the file.
pub fn encode_with(
    encoder: &WebpEncoder,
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
    encode_with(&WebpEncoder::new(), image, &Metadata::default(), &options)
}

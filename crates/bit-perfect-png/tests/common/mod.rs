// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Three decoders, and a reader of chunks that checks their checksums.

#![allow(dead_code, clippy::default_numeric_fallback)]

use std::io::Cursor;

use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::libpng;
use bit_perfect_core::{
    ChannelLayout, EncodeError, EncodeOptions, EncodedPayload, ImageEncoder, Metadata,
    PayloadColor, PayloadLayout,
};
use bit_perfect_png::PngEncoder;

pub const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub struct Chunk {
    pub name: String,
    pub data: Vec<u8>,
}

/// CRC-32 by its definition, one bit at a time.
fn crc(bytes: impl Iterator<Item = u8>) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
    }
    !crc
}

/// The chunks of a file, if it is well formed down to its last byte.
pub fn chunks(file: &[u8]) -> Result<Vec<Chunk>, String> {
    let mut rest = file.strip_prefix(SIGNATURE).ok_or("no signature")?;
    let mut chunks = Vec::new();
    while let Some((length, tail)) = rest.split_first_chunk() {
        let length = usize::try_from(u32::from_be_bytes(*length)).map_err(|e| e.to_string())?;
        if tail.len() < length + 8 {
            return Err("a chunk is cut".into());
        }
        let (content, tail) = tail.split_at(length + 4);
        let (stored, tail) = tail.split_first_chunk().ok_or("no checksum")?;
        let name = String::from_utf8_lossy(&content[..4]).into_owned();
        if u32::from_be_bytes(*stored) != crc(content.iter().copied()) {
            return Err(format!("{name} has a wrong checksum"));
        }
        chunks.push(Chunk {
            name,
            data: content[4..].to_vec(),
        });
        rest = tail;
    }
    if !rest.is_empty() || chunks.last().is_none_or(|c| c.name != "IEND") {
        return Err("the file does not end with IEND".into());
    }
    Ok(chunks)
}

pub fn names(file: &[u8]) -> Vec<String> {
    let chunks = chunks(file).unwrap();
    chunks.into_iter().map(|c| c.name).collect()
}

/// The content of the only chunk with this name.
pub fn chunk(file: &[u8], name: &str) -> Vec<u8> {
    let mut found = chunks(file).unwrap().into_iter().filter(|c| c.name == name);
    let data = found.next().unwrap_or_else(|| panic!("no {name}")).data;
    assert!(found.next().is_none(), "{name} is repeated");
    data
}

/// The chunks of `IDAT`, joined.
pub fn payload(file: &[u8]) -> Result<Vec<u8>, String> {
    let chunks = chunks(file)?;
    let parts = chunks.into_iter().filter(|c| c.name == "IDAT");
    Ok(parts.flat_map(|c| c.data).collect())
}

/// The colors in `PLTE` and `tRNS`.
pub fn palette(file: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    let chunks = chunks(file)?;
    let find = |name: &str| chunks.iter().find(|c| c.name == name);
    let rgb = &find("PLTE").ok_or("no palette")?.data;
    let alpha = find("tRNS").map_or(&[][..], |c| &c.data);
    let colors = rgb.chunks_exact(3).enumerate();
    Ok(colors
        .map(|(i, c)| [c[0], c[1], c[2], alpha.get(i).copied().unwrap_or(255)])
        .collect())
}

pub fn push_chunk(file: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    file.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    file.extend(name);
    file.extend(data);
    let crc = crc(name.iter().chain(data).copied());
    file.extend(crc.to_be_bytes());
}

/// Signature, `IHDR`, `PLTE` and `tRNS`, written from a layout by other code
/// than the one of the encoder.
pub fn header(layout: &PayloadLayout) -> Vec<u8> {
    let mut file = SIGNATURE.to_vec();
    let mut colors = Vec::new();
    let color_type = match &layout.color {
        PayloadColor::Gray { transparent } => {
            if let Some(v) = transparent {
                push_chunk(&mut colors, b"tRNS", &v.to_be_bytes());
            }
            0
        }
        PayloadColor::Rgb { transparent } => {
            if let Some(v) = transparent {
                push_chunk(&mut colors, b"tRNS", &v.map(u16::to_be_bytes).concat());
            }
            2
        }
        PayloadColor::Indexed { palette } => {
            let rgb: Vec<u8> = palette.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
            push_chunk(&mut colors, b"PLTE", &rgb);
            let alpha: Vec<u8> = palette.iter().map(|c| c[3]).collect();
            push_chunk(&mut colors, b"tRNS", &alpha);
            3
        }
        PayloadColor::GrayAlpha => 4,
        PayloadColor::Rgba => 6,
    };
    let mut data = layout.width.to_be_bytes().to_vec();
    data.extend(layout.height.to_be_bytes());
    data.extend([layout.bit_depth, color_type, 0, 0, 0]);
    push_chunk(&mut file, b"IHDR", &data);
    file.extend(colors);
    file
}

pub fn wrap(payload: &EncodedPayload) -> Vec<u8> {
    let mut file = header(&payload.layout);
    push_chunk(&mut file, b"IDAT", &payload.data);
    push_chunk(&mut file, b"IEND", &[]);
    file
}

/// A reader of the `png` crate that expands palettes, transparent colors and
/// less than 8 bits.
pub fn png_reader(file: &[u8]) -> Result<png::Reader<Cursor<&[u8]>>, String> {
    let mut decoder = png::Decoder::new(Cursor::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    decoder.read_info().map_err(|e| e.to_string())
}

/// The next image of a file, which has more than one if it is an animation.
pub fn next_frame(reader: &mut png::Reader<Cursor<&[u8]>>) -> Result<Image, String> {
    let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    data.truncate(info.buffer_size());
    let samples = if info.bit_depth == png::BitDepth::Sixteen {
        let pairs = data.chunks_exact(2);
        SampleBuf::U16(pairs.map(|p| u16::from_be_bytes([p[0], p[1]])).collect())
    } else {
        SampleBuf::U8(data)
    };
    Ok(Image {
        width: info.width,
        height: info.height,
        layout: match info.color_type {
            png::ColorType::Grayscale => ChannelLayout::Gray,
            png::ColorType::GrayscaleAlpha => ChannelLayout::GrayAlpha,
            png::ColorType::Rgb => ChannelLayout::Rgb,
            png::ColorType::Rgba => ChannelLayout::Rgba,
            png::ColorType::Indexed => return Err("the palette was not expanded".into()),
        },
        samples,
    })
}

pub fn decode_with_png(file: &[u8]) -> Result<Image, String> {
    let mut reader = png_reader(file)?;
    let image = next_frame(&mut reader)?;
    reader.finish().map_err(|e| e.to_string())?;
    Ok(image)
}

pub fn decode_with_lodepng(file: &[u8]) -> Result<Image, String> {
    let decoded = lodepng::decode_memory(file, lodepng::ColorType::RGBA, 16);
    let lodepng::Image::RGBA16(bitmap) = decoded.map_err(|e| e.to_string())? else {
        return Err("not the form requested".into());
    };
    // The samples have the byte order of the file, whatever the machine.
    let samples = bitmap
        .buffer
        .iter()
        .flat_map(|p| [p.r, p.g, p.b, p.a].map(u16::from_be))
        .collect();
    Ok(Image {
        width: u32::try_from(bitmap.width).map_err(|e| e.to_string())?,
        height: u32::try_from(bitmap.height).map_err(|e| e.to_string())?,
        layout: ChannelLayout::Rgba,
        samples: SampleBuf::U16(samples),
    })
}

pub fn assert_decodes_to(file: &[u8], image: &Image) {
    for (name, decoded) in [
        ("libpng", libpng::decode(file)),
        ("png", decode_with_png(file)),
        ("lodepng", decode_with_lodepng(file)),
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

pub fn rgba(width: u32, height: u32, color: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Image {
        width,
        height,
        layout: ChannelLayout::Rgba,
        samples: SampleBuf::U8(pixels.flat_map(|(x, y)| color(x, y)).collect()),
    }
}

pub fn set_pixel(image: &mut Image, (x, y): (u32, u32), color: &[u16]) {
    let channels = usize::from(image.layout.channels());
    assert_eq!(color.len(), channels);
    let start = usize::try_from(y * image.width + x).unwrap() * channels;
    match &mut image.samples {
        SampleBuf::U8(samples) => {
            for (sample, &value) in samples[start..].iter_mut().zip(color) {
                *sample = u8::try_from(value).unwrap();
            }
        }
        SampleBuf::U16(samples) => samples[start..start + channels].copy_from_slice(color),
    }
}

/// Encodes without metadata, and checks the pixels of the file.
pub fn encode(encoder: &PngEncoder, image: &Image) -> Result<Vec<u8>, EncodeError> {
    let file = encoder.encode(
        image.view(),
        &Metadata::default(),
        &EncodeOptions::default(),
    )?;
    assert_decodes_to(&file, image);
    Ok(file)
}

pub fn layout(encoder: &PngEncoder, image: &Image) -> PayloadLayout {
    let payload = encoder.encode_payload(image.view(), &EncodeOptions::default());
    payload.unwrap().layout
}

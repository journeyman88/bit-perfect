// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The JP2 file around the codestream (annex I).

use bit_perfect_core::{Metadata, PayloadColor, PayloadLayout};

const XMP: [u8; 16] = [
    0xbe, 0x7a, 0xcf, 0xcb, 0x97, 0xa9, 0x42, 0xe8, 0x9c, 0x71, 0x99, 0x94, 0x91, 0xe3, 0xaf, 0xac,
];
/// The standard has no place for EXIF. This is the one that other programs use.
const EXIF: [u8; 16] = *b"JpgTiffExif->JP2";

/// Appends a box. The content is in parts.
fn write_box(file: &mut Vec<u8>, name: [u8; 4], parts: &[&[u8]]) {
    let content: u64 = parts.iter().map(|part| part.len() as u64).sum();
    file.extend(box_header(name, content));
    for part in parts {
        file.extend(*part);
    }
}

/// The length and the name of a box. A length that needs more than 32 bits
/// comes after the name.
fn box_header(name: [u8; 4], content: u64) -> Vec<u8> {
    let mut header = Vec::with_capacity(16);
    if let Ok(length) = u32::try_from(content + 8) {
        header.extend(length.to_be_bytes());
        header.extend(name);
    } else {
        header.extend(1_u32.to_be_bytes());
        header.extend(name);
        header.extend((content + 16).to_be_bytes());
    }
    header
}

/// The header box, `jp2h`.
pub fn header(layout: &PayloadLayout, icc_profile: Option<&[u8]>) -> Vec<u8> {
    let (components, colors, has_alpha) = match &layout.color {
        PayloadColor::Gray { .. } => (1_u8, 1_u8, false),
        PayloadColor::GrayAlpha => (2, 1, true),
        PayloadColor::Rgb { .. } => (3, 3, false),
        PayloadColor::Rgba => (4, 3, true),
        PayloadColor::Indexed { palette } => (1, 3, palette.iter().any(|c| c[3] != u8::MAX)),
    };
    let mut boxes = Vec::new();
    let image = [
        &layout.height.to_be_bytes()[..],
        &layout.width.to_be_bytes(),
        // The compression is always 7, the color space is known, and there
        // are no intellectual property rights.
        &[0, components, layout.bit_depth - 1, 7, 0, 0],
    ];
    write_box(&mut boxes, *b"ihdr", &image);
    match icc_profile {
        Some(profile) => write_box(&mut boxes, *b"colr", &[&[2, 0, 0], profile]),
        None => {
            let space = if colors == 1 { 17 } else { 16 };
            write_box(&mut boxes, *b"colr", &[&[1, 0, 0, 0, 0, 0, space]]);
        }
    }
    let channels = colors + u8::from(has_alpha);
    if let PayloadColor::Indexed { palette } = &layout.color {
        let count = u16::try_from(palette.len()).expect("at most 256 colors");
        let mut table = count.to_be_bytes().to_vec();
        table.push(channels);
        table.extend((0..channels).map(|_| 7));
        for color in palette {
            table.extend(&color[..channels.into()]);
        }
        write_box(&mut boxes, *b"pclr", &[&table]);
        let mapping: Vec<u8> = (0..channels).flat_map(|c| [0, 0, 1, c]).collect();
        write_box(&mut boxes, *b"cmap", &[&mapping]);
    }
    if has_alpha {
        let mut definitions = vec![0, channels];
        for color in 0..colors {
            definitions.extend([0, color, 0, 0, 0, color + 1]);
        }
        // Straight alpha of the whole image.
        definitions.extend([0, colors, 0, 1, 0, 0]);
        write_box(&mut boxes, *b"cdef", &[&definitions]);
    }
    let mut header = Vec::new();
    write_box(&mut header, *b"jp2h", &[&boxes]);
    header
}

/// A file with the codestream and the metadata.
pub fn file(codestream: &[u8], layout: &PayloadLayout, metadata: &Metadata<'_>) -> Vec<u8> {
    let mut file = Vec::new();
    write_box(&mut file, *b"jP  ", &[b"\r\n\x87\n"]);
    write_box(&mut file, *b"ftyp", &[b"jp2 \0\0\0\0jp2 "]);
    file.extend(header(layout, metadata.icc_profile));
    for (id, data) in [(&EXIF, metadata.exif), (&XMP, metadata.xmp)] {
        if let Some(data) = data {
            write_box(&mut file, *b"uuid", &[id, data]);
        }
    }
    file.reserve_exact(codestream.len() + 16);
    write_box(&mut file, *b"jp2c", &[codestream]);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_boxes_have_an_extended_length() {
        let header = |content| box_header(*b"jp2c", content);
        assert_eq!(header(0), *b"\0\0\0\x08jp2c");
        let max = u64::from(u32::MAX) - 8;
        assert_eq!(header(max), *b"\xff\xff\xff\xffjp2c");
        let long = header(max + 1);
        assert_eq!(long, *b"\0\0\0\x01jp2c\0\0\0\x01\0\0\0\x08");
    }
}

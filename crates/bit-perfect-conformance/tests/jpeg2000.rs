// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Three decoders give back the images that OpenJPEG encodes.

use bit_perfect_conformance::images::{self, Image};
use bit_perfect_conformance::j2k::{self, Color, MqDecoder};
use bit_perfect_conformance::jpeg2000::{self, Planes};
use bit_perfect_conformance::openjpeg::{self, Settings};

fn decode_strictly(data: &[u8]) -> Result<Planes, String> {
    Ok(j2k::decode(data)?.planes())
}

fn check(name: &str, image: &Image, settings: &Settings) {
    let name = format!("{name} with {settings:?}");
    let file = openjpeg::encode(image, settings).unwrap_or_else(|e| panic!("{name}: {e}"));
    let codestream = if settings.container {
        let jp2 = j2k::container(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(jp2.alpha, image.layout.has_alpha());
        let gray = image.layout.channels() < 3;
        assert_eq!(jp2.color, if gray { Color::Gray } else { Color::Srgb });
        for decode in [openjpeg::decode, jpeg2000::decode] {
            let decoded = decode(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(decoded == *image, "{name}");
        }
        jp2.codestream
    } else {
        file
    };
    for decode in [
        openjpeg::decode_codestream,
        jpeg2000::decode_codestream,
        decode_strictly,
    ] {
        let planes = decode(&codestream).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(planes.into_image().unwrap() == *image, "{name}");
    }
}

#[test]
fn images_survive_a_round_trip() {
    for test in images::all() {
        for container in [true, false] {
            let settings = Settings {
                container,
                ..Settings::default()
            };
            check(&test.name, &test.image, &settings);
        }
    }
}

#[test]
fn settings_are_respected() {
    for (name, image) in images::benchmark() {
        for settings in [
            Settings::default(),
            Settings {
                levels: 0,
                ..Settings::default()
            },
            Settings {
                levels: 2,
                color_transform: false,
                ..Settings::default()
            },
            Settings {
                block: (32, 16),
                tile: Some(100),
                ..Settings::default()
            },
        ] {
            check(name, &image, &settings);
            let file = openjpeg::encode(&image, &settings).unwrap();
            let stream = j2k::decode(&j2k::container(&file).unwrap().codestream).unwrap();
            let tile = &stream.tiles[0];
            assert_eq!(tile.styles[0].levels, settings.levels);
            assert_eq!(
                tile.styles[0].block,
                (settings.block.0.into(), settings.block.1.into())
            );
            assert_eq!(
                tile.color_transform,
                settings.color_transform && image.layout.channels() > 2
            );
            assert_eq!(stream.tiles.len(), settings.tile.map_or(1, |_| 12));
        }
    }
}

#[test]
fn defects_are_reported() {
    let (_, image) = &images::benchmark()[0];
    let file = openjpeg::encode(image, &Settings::default()).unwrap();
    let stream = j2k::container(&file).unwrap().codestream;
    for length in [0, 1, 50, file.len() / 2, file.len() - 2] {
        assert!(j2k::container(&file[..length]).is_err(), "{length} bytes");
        assert!(openjpeg::decode(&file[..length]).is_err(), "{length} bytes");
    }
    for length in [0, 60, stream.len() / 2, stream.len() - 1] {
        assert!(j2k::decode(&stream[..length]).is_err(), "{length} bytes");
    }
    assert!(j2k::decode(&[&stream[..], &[0]].concat()).is_err());
    // One more byte before the end, which the other decoders accept.
    let end = stream.len() - 2;
    let mut longer = [&stream[..end], &[0], &stream[end..]].concat();
    assert!(j2k::decode(&longer).is_err());
    // Also if the tile declares it.
    let start = longer.windows(2).position(|w| w == [0xff, 0x90]).unwrap() + 6;
    let declared = u32::from_be_bytes(longer[start..start + 4].try_into().unwrap());
    longer[start..start + 4].copy_from_slice(&(declared + 1).to_be_bytes());
    let message = j2k::decode(&longer).unwrap_err();
    assert!(message.contains("bytes after tile"), "{message}");
}

/// The test sequence of annex C of JPEG 2000 and of H.2 of JBIG2, which have
/// the same coder: 256 bits, all in one context that starts from state 0.
#[test]
fn the_arithmetic_decoder_reads_the_sequence_of_the_standard() {
    let coded = [
        0x84, 0xc7, 0x3b, 0xfc, 0xe1, 0xa1, 0x43, 0x04, 0x02, 0x20, 0x00, 0x00, 0x41, 0x0d, 0xbb,
        0x86, 0xf4, 0x31, 0x7f, 0xff, 0x88, 0xff, 0x37, 0x47, 0x1a, 0xdb, 0x6a, 0xdf, 0xff, 0xac,
    ];
    let plain = [
        0x00, 0x02, 0x00, 0x51, 0x00, 0x00, 0x00, 0xc0, 0x03, 0x52, 0x87, 0x2a, 0xaa, 0xaa, 0xaa,
        0xaa, 0x82, 0xc0, 0x20, 0x00, 0xfc, 0xd7, 0x9e, 0xf6, 0xbf, 0x7f, 0xed, 0x90, 0x4f, 0x46,
        0xa3, 0xbf,
    ];
    let mut decoder = MqDecoder::new(&coded);
    for (i, byte) in plain.into_iter().enumerate() {
        // Context 1 starts from state 0.
        let decoded = (0..8).fold(0, |value, _| value << 1 | decoder.decode(1));
        assert_eq!(decoded, byte, "byte {i}");
    }
}

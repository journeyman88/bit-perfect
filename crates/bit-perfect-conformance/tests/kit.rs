// SPDX-License-Identifier: Apache-2.0

//! The kit accepts a correct encoder and detects defective ones.
//!
//! The encoder is `Raw`, which stores the samples as they are.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

use bit_perfect_conformance::golden;
use bit_perfect_conformance::images::{Image, SampleBuf};
use bit_perfect_conformance::kit::{self, Codec, PaletteSetting};
use bit_perfect_core::{
    ChannelLayout, EncodeError, EncodeOptions, EncodedPayload, FormatInfo, ImageEncoder, ImageView,
    Metadata, MetadataKind, Palette, PayloadColor, PayloadLayout, Samples,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Defect {
    None,
    Threading,
    Repetition,
    TransparentColor,
    OtherPayload,
    WrongLayout,
    PaletteOrder,
    PaletteMissingColor,
    BitDepth,
}

struct Raw {
    defect: Defect,
    max_bit_depth: u8,
    palette: Option<Palette>,
    calls: AtomicU8,
}

impl Raw {
    fn new(defect: Defect) -> Self {
        Self {
            defect,
            max_bit_depth: 16,
            palette: None,
            calls: AtomicU8::new(0),
        }
    }

    fn payload(
        &self,
        image: ImageView<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError> {
        self.format().check_size(image)?;
        let (bit_depth, color, mut data) = match &self.palette {
            Some(palette) => self.indexed(palette, image)?,
            None => self.direct(image)?,
        };
        // The last byte is not a sample: readers ignore it.
        data.push(match self.defect {
            Defect::Threading => u8::from(options.single_thread),
            Defect::Repetition => self.calls.fetch_add(1, Ordering::Relaxed),
            _ => 0,
        });
        Ok(EncodedPayload {
            data,
            layout: PayloadLayout {
                width: image.width(),
                height: image.height(),
                bit_depth,
                color,
            },
        })
    }

    fn direct(&self, image: ImageView<'_>) -> Result<(u8, PayloadColor, Vec<u8>), EncodeError> {
        let color = match image.layout() {
            ChannelLayout::Gray => PayloadColor::Gray { transparent: None },
            ChannelLayout::GrayAlpha => PayloadColor::GrayAlpha,
            ChannelLayout::Rgb => PayloadColor::Rgb { transparent: None },
            ChannelLayout::Rgba => PayloadColor::Rgba,
        };
        let (depth, mut data) = match image.samples() {
            Samples::U8(samples) => (8, samples.to_vec()),
            Samples::U16(samples) if self.max_bit_depth == 16 => {
                (16, samples.iter().flat_map(|v| v.to_be_bytes()).collect())
            }
            Samples::U16(samples) => {
                let exact = samples.iter().all(|v| v % 257 == 0);
                if !exact && self.defect != Defect::BitDepth {
                    return Err(EncodeError::UnsupportedBitDepth {
                        bit_depth: 16,
                        max_bit_depth: 8,
                    });
                }
                (8, samples.iter().map(|v| v.to_be_bytes()[0]).collect())
            }
        };
        if self.defect == Defect::TransparentColor && color == PayloadColor::Rgba && depth == 8 {
            for pixel in data.chunks_exact_mut(4).filter(|p| p[3] == 0) {
                pixel.fill(0);
            }
        }
        Ok((depth, color, data))
    }

    fn indexed(
        &self,
        palette: &Palette,
        image: ImageView<'_>,
    ) -> Result<(u8, PayloadColor, Vec<u8>), EncodeError> {
        let mut colors = palette.colors().to_vec();
        let mut indices = match palette.indices(image) {
            Err(EncodeError::ColorNotInPalette { .. })
                if self.defect == Defect::PaletteMissingColor =>
            {
                vec![0; (image.width() * image.height()) as usize]
            }
            result => result?,
        };
        if self.defect == Defect::PaletteOrder {
            // Still lossless.
            colors.reverse();
            for index in &mut indices {
                *index = u8::try_from(colors.len()).unwrap() - 1 - *index;
            }
        }
        Ok((8, PayloadColor::Indexed { palette: colors }, indices))
    }
}

impl ImageEncoder for Raw {
    fn format(&self) -> FormatInfo {
        FormatInfo {
            name: "Raw",
            extension: "raw",
            media_type: "image/x-raw",
            max_width: 1000,
            max_height: 1000,
        }
    }

    fn encode(
        &self,
        image: ImageView<'_>,
        metadata: &Metadata<'_>,
        options: &EncodeOptions,
    ) -> Result<Vec<u8>, EncodeError> {
        if metadata.icc_profile.is_some() {
            return Err(EncodeError::UnsupportedMetadata {
                kind: MetadataKind::IccProfile,
                reason: "the format has no metadata",
            });
        }
        Ok(wrap(&self.payload(image, options)?))
    }

    fn encode_payload(
        &self,
        image: ImageView<'_>,
        options: &EncodeOptions,
    ) -> Result<EncodedPayload, EncodeError> {
        let mut payload = self.payload(image, options)?;
        match self.defect {
            Defect::OtherPayload => payload.data.push(0),
            Defect::WrongLayout => {
                let layout = &mut payload.layout;
                std::mem::swap(&mut layout.width, &mut layout.height);
            }
            _ => {}
        }
        Ok(payload)
    }
}

/// Width, height, depth, kind of color, size of the palette, palette, payload.
fn wrap(payload: &EncodedPayload) -> Vec<u8> {
    let layout = &payload.layout;
    let (kind, palette): (u8, &[[u8; 4]]) = match &layout.color {
        PayloadColor::Gray { .. } => (0, &[]),
        PayloadColor::GrayAlpha => (1, &[]),
        PayloadColor::Rgb { .. } => (2, &[]),
        PayloadColor::Rgba => (3, &[]),
        PayloadColor::Indexed { palette } => (4, palette),
    };
    let mut file = Vec::new();
    file.extend(layout.width.to_le_bytes());
    file.extend(layout.height.to_le_bytes());
    file.extend([layout.bit_depth, kind]);
    file.extend(u16::try_from(palette.len()).unwrap().to_le_bytes());
    file.extend(palette.concat());
    file.extend(&payload.data);
    file
}

fn read_palette(file: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    let len = usize::from(u16::from_le_bytes([file[10], file[11]]));
    Ok(file[12..12 + 4 * len]
        .chunks_exact(4)
        .map(|c| [c[0], c[1], c[2], c[3]])
        .collect())
}

fn extract_payload(file: &[u8]) -> Result<Vec<u8>, String> {
    Ok(file[12 + 4 * read_palette(file)?.len()..].to_vec())
}

fn decode(file: &[u8]) -> Result<Image, String> {
    let size = |i: usize| u32::from_le_bytes(file[i..i + 4].try_into().unwrap());
    let palette = read_palette(file)?;
    let payload = extract_payload(file)?;
    let (_, data) = payload.split_last().ok_or("no payload")?;
    let (layout, data) = match file[9] {
        0 => (ChannelLayout::Gray, data.to_vec()),
        1 => (ChannelLayout::GrayAlpha, data.to_vec()),
        2 => (ChannelLayout::Rgb, data.to_vec()),
        3 => (ChannelLayout::Rgba, data.to_vec()),
        4 => {
            let colors = data.iter().flat_map(|&i| palette[usize::from(i)]);
            (ChannelLayout::Rgba, colors.collect())
        }
        kind => return Err(format!("unknown kind {kind}")),
    };
    let samples = if file[8] == 16 {
        let words = data.chunks_exact(2);
        SampleBuf::U16(words.map(|b| u16::from_be_bytes([b[0], b[1]])).collect())
    } else {
        SampleBuf::U8(data)
    };
    Ok(Image {
        width: size(0),
        height: size(4),
        layout,
        samples,
    })
}

/// Runs `f` on the description of a `Raw` with `defect`.
fn with_codec<T>(defect: Defect, max_bit_depth: u8, f: impl FnOnce(&Codec<'_>) -> T) -> T {
    f(&Codec {
        encoder: &Raw {
            max_bit_depth,
            ..Raw::new(defect)
        },
        max_bit_depth,
        decoders: &[("decode", &decode)],
        extract_payload: &extract_payload,
        wrap_payload: &|payload| Ok(wrap(payload)),
        palette: Some(PaletteSetting {
            encoder: &move |palette| {
                Box::new(Raw {
                    palette: Some(palette),
                    ..Raw::new(defect)
                })
            },
            read: &read_palette,
        }),
    })
}

fn failures(defect: Defect, max_bit_depth: u8) -> Vec<String> {
    with_codec(defect, max_bit_depth, |codec| kit::run(codec).1)
}

#[test]
fn correct_encoder_passes() {
    for max_bit_depth in [8, 16] {
        assert_eq!(failures(Defect::None, max_bit_depth), [""; 0]);
    }
}

#[test]
fn defects_are_detected() {
    for (defect, max_bit_depth, case, message) in [
        (
            Defect::Threading,
            16,
            "rgba8-noise-binary-33x17/e3/Photo",
            "depends on single_thread",
        ),
        (
            Defect::Repetition,
            16,
            "gray8-flat-opaque-33x17/e5/Generic",
            "the output",
        ),
        (
            Defect::TransparentColor,
            16,
            "rgba8-noise-binary-33x17/e9/Graphics",
            "the file is not lossless",
        ),
        (
            Defect::OtherPayload,
            16,
            "rgb16-few-opaque-33x17/e0/Generic",
            "not the one from encode_payload",
        ),
        (
            Defect::WrongLayout,
            16,
            "gray8-noise-binary-37x1/e5/Generic",
            "the file rebuilt from the payload has another size",
        ),
        (
            Defect::PaletteOrder,
            16,
            "palette-a/e0",
            "the stored palette",
        ),
        (
            Defect::PaletteMissingColor,
            16,
            "palette-missing",
            "was accepted",
        ),
        (
            Defect::BitDepth,
            8,
            "gray16-noise-opaque-33x17/e5/Generic",
            "too deep for the format",
        ),
    ] {
        let failures = failures(defect, max_bit_depth);
        assert!(
            failures
                .iter()
                .any(|f| f.starts_with(&format!("{case}: ")) && f.contains(message)),
            "{defect:?} was not detected in {case}; failures: {:#?}",
            &failures[..failures.len().min(5)]
        );
    }
}

/// A golden file of its own for each test.
fn golden_path(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_file(&path);
    path
}

#[test]
fn golden_hashes_are_checked_and_never_written() {
    let path = golden_path("kit-golden.txt");
    let (entries, _) = with_codec(Defect::None, 16, kit::run);

    let missing = golden::check(&path, &entries, false);
    assert_eq!(missing.len(), entries.len());
    assert!(missing[0].contains("no golden hash"), "{}", missing[0]);
    assert!(!path.exists(), "a check wrote the file");

    assert_eq!(golden::check(&path, &entries, true), [""; 0]);
    assert_eq!(golden::check(&path, &entries, false), [""; 0]);

    let recorded = fs::read_to_string(&path).unwrap();
    let mut changed = entries.clone();
    let case = "rgba8-noise-binary-33x17/e3/Photo";
    changed.insert(case.into(), "other".into());
    let different = golden::check(&path, &changed, false);
    assert_eq!(different.len(), 1);
    assert!(different[0].starts_with(&format!("{case}: the output changed")));

    changed.remove(case);
    let stale = golden::check(&path, &changed, false);
    assert_eq!(stale.len(), 1);
    assert!(stale[0].contains("does not exist"), "{}", stale[0]);
    assert_eq!(fs::read_to_string(&path).unwrap(), recorded);
}

#[test]
fn encoders_work_through_the_common_interface() {
    let palette = Palette::new([[1, 1, 1, 255], [2, 2, 2, 255]]).unwrap();
    let with_palette = Raw {
        palette: Some(palette),
        ..Raw::new(Defect::None)
    };
    let encoders: [Box<dyn ImageEncoder>; 2] =
        [Box::new(Raw::new(Defect::None)), Box::new(with_palette)];
    let samples = [2, 1, 2];
    let image = ImageView::new(3, 1, ChannelLayout::Gray, Samples::U8(&samples)).unwrap();

    let colors = std::thread::scope(|scope| {
        let payloads = encoders.each_ref().map(|encoder| {
            scope.spawn(move || encoder.encode_payload(image, &EncodeOptions::default()))
        });
        payloads.map(|p| p.join().unwrap().unwrap().layout.color)
    });
    assert_eq!(colors[0], PayloadColor::Gray { transparent: None });
    let palette = vec![[1, 1, 1, 255], [2, 2, 2, 255]];
    assert_eq!(colors[1], PayloadColor::Indexed { palette });
}

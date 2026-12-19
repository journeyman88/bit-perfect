// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The checks every encoder must pass.
//!
//! A codec describes itself with a [`Codec`] and calls [`assert_conforms`] in
//! one of its tests.

use std::path::Path;
use std::thread;

use bit_perfect_core::{
    Effort, EncodeError, EncodeOptions, EncodedPayload, ImageEncoder, Metadata, Palette,
    PayloadColor, Preset,
};

use crate::golden::{self, Entries};
use crate::images::{self, Image, SampleBuf, TestImage};

/// A function that gets `T` from a file, or explains why it cannot.
pub type Read<'a, T> = &'a dyn Fn(&[u8]) -> Result<T, String>;

/// What the kit needs to know about a codec.
pub struct Codec<'a> {
    pub encoder: &'a dyn ImageEncoder,
    /// The most bits per sample that the format stores.
    pub max_bit_depth: u8,
    /// At least one decoder that shares no code with the encoder, with a name
    /// for the messages.
    pub decoders: &'a [(&'a str, Read<'a, Image>)],
    /// Takes the payload out of a file, its parts joined in order.
    pub extract_payload: Read<'a, Vec<u8>>,
    /// Builds a file around a payload, from its layout alone.
    pub wrap_payload: &'a dyn Fn(&EncodedPayload) -> Result<Vec<u8>, String>,
    /// For an encoder that accepts a palette.
    pub palette: Option<PaletteSetting<'a>>,
}

/// How to test the palette setting of an encoder.
pub struct PaletteSetting<'a> {
    /// The encoder, with a requested palette.
    pub encoder: &'a dyn Fn(Palette) -> Box<dyn ImageEncoder>,
    /// Reads the palette stored in a file.
    pub read: Read<'a, Vec<[u8; 4]>>,
}

/// Runs every check, and compares the output with the golden file at
/// `golden`, or writes it if [`golden::update_requested`].
///
/// Panics with the list of failures, if any.
pub fn assert_conforms(codec: &Codec<'_>, golden: &Path) {
    let (entries, mut failures) = run(codec);
    // Hashes of an encoder that is wrong must not be recorded.
    if failures.is_empty() {
        failures = golden::check(golden, &entries, golden::update_requested());
    }
    assert!(
        failures.is_empty(),
        "{} failures, of which the first are:\n{}",
        failures.len(),
        failures[..failures.len().min(20)].join("\n")
    );
}

/// Runs every check except the golden hashes. Returns the entries for the
/// golden file and the failures, each starting with the name of its case.
pub fn run(codec: &Codec<'_>) -> (Entries, Vec<String>) {
    assert!(!codec.decoders.is_empty(), "a decoder is needed");
    let mut entries = Entries::new();
    let mut failures = Vec::new();
    let mut record = |name: String, result: Result<String, String>| match result {
        Ok(entry) => {
            let previous = entries.insert(name, entry);
            assert!(previous.is_none(), "two cases have the same name");
        }
        Err(message) => failures.push(format!("{name}: {message}")),
    };

    for test in images::all() {
        for options in options_for(&test) {
            let name = format!(
                "{}/e{}/{:?}",
                test.name,
                options.effort.level(),
                options.preset
            );
            record(name, check_case(codec, &test.image, &options));
        }
    }
    if let Some(setting) = &codec.palette {
        check_palettes(codec, setting, &mut record);
    }
    (entries, failures)
}

/// The options to test an image with; threading is varied by each case.
fn options_for(test: &TestImage) -> Vec<EncodeOptions> {
    const PRESETS: [Preset; 4] = [
        Preset::Generic,
        Preset::Photo,
        Preset::Picture,
        Preset::Graphics,
    ];
    let default = Effort::default().level();
    let mut all = Vec::new();
    for level in Effort::MIN.level()..=Effort::MAX.level() {
        for preset in PRESETS {
            let main = preset == Preset::Generic && [0, default, 9].contains(&level);
            if test.every_option || main || level == default {
                all.push(
                    EncodeOptions::default()
                        .with_effort(Effort::new(level).expect("valid level"))
                        .with_preset(preset),
                );
            }
        }
    }
    all
}

/// What both functions give for one image.
type Output = (Vec<u8>, EncodedPayload);

fn encode(
    encoder: &dyn ImageEncoder,
    image: &Image,
    options: &EncodeOptions,
) -> Result<Output, EncodeError> {
    let file = encoder.encode(image.view(), &Metadata::default(), options)?;
    let payload = encoder.encode_payload(image.view(), options)?;
    Ok((file, payload))
}

/// Encodes with one thread, with several, and concurrently; fails if the
/// results are not identical.
fn encode_stable(
    encoder: &dyn ImageEncoder,
    image: &Image,
    options: &EncodeOptions,
) -> Result<Result<Output, EncodeError>, String> {
    let single = options.clone().with_single_thread(true);
    let multi = options.clone().with_single_thread(false);
    let expected = encode(encoder, image, &single);
    if encode(encoder, image, &multi) != expected {
        return Err("the output depends on single_thread".into());
    }
    let same = thread::scope(|scope| {
        let runs = [&single, &multi].map(|o| scope.spawn(move || encode(encoder, image, o)));
        runs.map(|run| run.join().expect("the encoder does not panic") == expected)
    });
    if same != [true, true] {
        return Err("the output changes when encoding again or concurrently".into());
    }
    Ok(expected)
}

/// Checks one image with one set of options and returns its golden entry.
fn check_case(codec: &Codec<'_>, image: &Image, options: &EncodeOptions) -> Result<String, String> {
    let result = encode_stable(codec.encoder, image, options)?;
    if codec.max_bit_depth < 16 && !image.fits_8_bits() {
        return match result {
            Err(EncodeError::UnsupportedBitDepth { .. }) => Ok("unsupported-bit-depth".into()),
            Err(e) => Err(format!("wrong error for the bit depth: {e}")),
            Ok(_) => Err("samples too deep for the format were accepted".into()),
        };
    }
    let output = result.map_err(|e| format!("encoding failed: {e}"))?;
    check_output(codec, image, &output)
}

fn check_output(
    codec: &Codec<'_>,
    image: &Image,
    (file, payload): &Output,
) -> Result<String, String> {
    check_decoding(codec, image, file, "the file")?;
    let extracted = (codec.extract_payload)(file)
        .map_err(|e| format!("the payload cannot be extracted: {e}"))?;
    if extracted != payload.data {
        return Err("the payload in the file is not the one from encode_payload".into());
    }
    let rebuilt = (codec.wrap_payload)(payload)
        .map_err(|e| format!("the file cannot be rebuilt from the payload: {e}"))?;
    check_decoding(codec, image, &rebuilt, "the file rebuilt from the payload")?;

    Ok(format!(
        "{} {}",
        golden::fingerprint(file),
        golden::fingerprint(&payload_bytes(payload))
    ))
}

fn check_decoding(codec: &Codec<'_>, image: &Image, file: &[u8], what: &str) -> Result<(), String> {
    for (name, decode) in codec.decoders {
        let decoded = decode(file).map_err(|e| format!("{name} cannot read {what}: {e}"))?;
        if (decoded.width, decoded.height) != (image.width, image.height) {
            return Err(format!(
                "{what} has another size, according to {name}: {}×{}",
                decoded.width, decoded.height
            ));
        }
        let (actual, expected) = (decoded.rgba16(), image.rgba16());
        if let Some(i) = (0..expected.len()).find(|&i| actual.get(i) != Some(&expected[i])) {
            return Err(format!(
                "{what} is not lossless, according to {name}: pixel {i} is {:?}, not {:?}",
                actual.get(i),
                expected[i]
            ));
        }
    }
    Ok(())
}

/// A payload and its layout as bytes, to take their hash.
fn payload_bytes(payload: &EncodedPayload) -> Vec<u8> {
    let layout = &payload.layout;
    let mut bytes = Vec::new();
    bytes.extend(layout.width.to_le_bytes());
    bytes.extend(layout.height.to_le_bytes());
    bytes.push(layout.bit_depth);
    let (kind, details): (u8, Vec<u8>) = match &layout.color {
        PayloadColor::Gray { transparent } => (
            0,
            transparent.iter().flat_map(|v| v.to_le_bytes()).collect(),
        ),
        PayloadColor::GrayAlpha => (1, Vec::new()),
        PayloadColor::Rgb { transparent } => (
            2,
            transparent
                .iter()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        ),
        PayloadColor::Rgba => (3, Vec::new()),
        PayloadColor::Indexed { palette } => (4, palette.concat()),
    };
    bytes.push(kind);
    bytes.extend((details.len() as u64).to_le_bytes());
    bytes.extend(details);
    bytes.extend(&payload.data);
    bytes
}

/// Two images that use some of the colors of one palette, and one image with
/// a color that the palette does not have.
fn check_palettes(
    codec: &Codec<'_>,
    setting: &PaletteSetting<'_>,
    record: &mut impl FnMut(String, Result<String, String>),
) {
    const COLORS: [[u8; 4]; 7] = [
        [200, 10, 10, 255],
        [10, 10, 10, 255],
        [10, 200, 10, 0],   // transparent, with a color
        [200, 10, 10, 255], // repeated
        [10, 10, 200, 128],
        [1, 2, 3, 255],   // never used
        [10, 200, 11, 0], // differs from another only under transparency
    ];
    let palette = Palette::new(COLORS).expect("valid palette");
    let encoder = (setting.encoder)(palette);
    let image = |indices: [usize; 3]| Image {
        width: 13,
        height: 7,
        layout: bit_perfect_core::ChannelLayout::Rgba,
        samples: SampleBuf::U8(
            (0..13 * 7)
                .flat_map(|i| COLORS[indices[i * i % 11 % 3]])
                .collect(),
        ),
    };

    let mut layouts = Vec::new();
    for (name, image) in [("a", image([0, 1, 2])), ("b", image([4, 6, 4]))] {
        for level in [0, 5, 9] {
            let options =
                EncodeOptions::default().with_effort(Effort::new(level).expect("valid level"));
            let mut check = || {
                let output = encode_stable(encoder.as_ref(), &image, &options)?
                    .map_err(|e| format!("encoding failed: {e}"))?;
                let entry = check_output(codec, &image, &output)?;
                let stored = (setting.read)(&output.0)
                    .map_err(|e| format!("the palette cannot be read: {e}"))?;
                if stored != COLORS {
                    return Err(format!("the stored palette is {stored:?}"));
                }
                let layout = output.1.layout;
                if matches!(layout.color, PayloadColor::Indexed { .. }) {
                    layouts.push((layout.bit_depth, layout.color));
                }
                Ok(entry)
            };
            record(format!("palette-{name}/e{level}"), check());
        }
    }
    layouts.dedup();
    if layouts.len() > 1 {
        let message = "the layout changes between images with the same palette";
        record("palette-layout".into(), Err(message.into()));
    }

    // The color differs from one of the palette only under transparency.
    let mut missing = image([0, 1, 2]);
    let SampleBuf::U8(samples) = &mut missing.samples else {
        unreachable!("the image has 8 bits");
    };
    for pixel in [(5, 2), (3, 4)] {
        let start = (pixel.1 * 13 + pixel.0) * 4;
        samples[start..start + 4].copy_from_slice(&[10, 200, 12, 0]);
    }
    let expected = EncodeError::ColorNotInPalette {
        color: [10, 200, 12, 0],
        bit_depth: 8,
        x: 5,
        y: 2,
    };
    let result = match encode_stable(encoder.as_ref(), &missing, &EncodeOptions::default()) {
        Err(message) => Err(message),
        Ok(Err(e)) if e == expected => Ok("color-not-in-palette".into()),
        Ok(Err(e)) => Err(format!("wrong error for a missing color: {e}")),
        Ok(Ok(_)) => Err("a color that is not in the palette was accepted".into()),
    };
    record("palette-missing".into(), result);
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! A reader of QOI files written from the specification, without care for
//! speed.
//!
//! It shares no code with the encoder, and refuses what the specification does
//! not allow or leaves uncertain, even if the usual decoders accept it.

pub type Pixel = [u8; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chunk {
    Rgb(u8, u8, u8),
    Rgba(Pixel),
    /// The position in the table.
    Index(u8),
    /// What to add to red, green and blue.
    Diff(i8, i8, i8),
    /// What to add to green, and then the further change of red and blue.
    Luma(i8, i8, i8),
    /// How many times the previous pixel occurs again.
    Run(u8),
}

impl Chunk {
    /// The bytes it takes.
    pub fn size(self) -> usize {
        match self {
            Self::Index(_) | Self::Diff(..) | Self::Run(_) => 1,
            Self::Luma(..) => 2,
            Self::Rgb(..) => 4,
            Self::Rgba(_) => 5,
        }
    }
}

/// What a decoder knows after some chunks.
#[derive(Debug, Clone)]
pub struct State {
    pub pixel: Pixel,
    table: [Pixel; 64],
    /// The position where only some decoders have the current color, because
    /// it comes from a run at the beginning.
    uncertain: Option<u8>,
    last: Option<Chunk>,
}

/// The position of a color in the table.
pub fn position([r, g, b, a]: Pixel) -> u8 {
    let sum = u32::from(r) * 3 + u32::from(g) * 5 + u32::from(b) * 7 + u32::from(a) * 11;
    u8::try_from(sum % 64).expect("below 64")
}

impl Default for State {
    fn default() -> Self {
        Self {
            pixel: [0, 0, 0, 255],
            table: [[0; 4]; 64],
            uncertain: None,
            last: None,
        }
    }
}

impl State {
    /// Applies a chunk, and returns how many pixels it gives, all equal to
    /// `self.pixel`.
    pub fn apply(&mut self, chunk: Chunk) -> Result<usize, String> {
        let [r, g, b, a] = self.pixel;
        let mut count = 1;
        match chunk {
            Chunk::Rgb(r, g, b) => self.pixel = [r, g, b, a],
            Chunk::Rgba(pixel) => self.pixel = pixel,
            Chunk::Index(i) => {
                if self.last == Some(chunk) {
                    return Err("two equal indices in a row".into());
                }
                if self.uncertain == Some(i) {
                    return Err("decoders differ on this entry of the table".into());
                }
                self.pixel = self.table[usize::from(i)];
                if position(self.pixel) != i {
                    return Err("an index is not the position of its color".into());
                }
            }
            Chunk::Diff(dr, dg, db) => {
                self.pixel = [
                    r.wrapping_add_signed(dr),
                    g.wrapping_add_signed(dg),
                    b.wrapping_add_signed(db),
                    a,
                ];
            }
            Chunk::Luma(dg, dr, db) => {
                self.pixel = [
                    r.wrapping_add_signed(dg + dr),
                    g.wrapping_add_signed(dg),
                    b.wrapping_add_signed(dg + db),
                    a,
                ];
            }
            Chunk::Run(length) => {
                if !(1..=62).contains(&length) {
                    return Err("invalid length of a run".into());
                }
                count = usize::from(length);
            }
        }
        let place = position(self.pixel);
        let entry = &mut self.table[usize::from(place)];
        if matches!(chunk, Chunk::Run(_)) {
            if *entry != self.pixel {
                self.uncertain = Some(place);
            }
        } else {
            *entry = self.pixel;
            if self.uncertain == Some(place) {
                self.uncertain = None;
            }
        }
        self.last = Some(chunk);
        Ok(count)
    }
}

/// What a file contains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents<'a> {
    pub width: u32,
    pub height: u32,
    pub channels: u8,
    pub color_space: u8,
    pub chunks: Vec<Chunk>,
    /// The bytes of the chunks.
    pub payload: &'a [u8],
    pub pixels: Vec<Pixel>,
}

const HEADER: usize = 14;
pub const END: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 1];

/// Reads a whole file, which must have nothing after the end marker.
pub fn read(file: &[u8]) -> Result<Contents<'_>, String> {
    let (header, rest) = file.split_at_checked(HEADER).ok_or("cut header")?;
    let payload = rest.strip_suffix(&END).ok_or("no end marker")?;
    if &header[..4] != b"qoif" {
        return Err("not a QOI file".into());
    }
    let number = |i: usize| u32::from_be_bytes(header[i..i + 4].try_into().expect("four bytes"));
    let (width, height, channels, color_space) = (number(4), number(8), header[12], header[13]);
    if width == 0 || height == 0 || !(3..=4).contains(&channels) || color_space > 1 {
        return Err("invalid header".into());
    }
    let count = width as usize * height as usize;
    let mut state = State::default();
    let (mut chunks, mut pixels) = (Vec::new(), Vec::new());
    let mut bytes = payload.iter().copied();
    while pixels.len() < count {
        let chunk = next(&mut bytes).ok_or("the chunks are cut")?;
        let given = state.apply(chunk)?;
        pixels.extend(std::iter::repeat_n(state.pixel, given));
        chunks.push(chunk);
    }
    if pixels.len() > count {
        return Err("a run goes beyond the image".into());
    }
    if bytes.next().is_some() {
        return Err("there is data after the image".into());
    }
    if channels == 3 && pixels.iter().any(|p| p[3] != 255) {
        return Err("transparent pixels with three channels".into());
    }
    Ok(Contents {
        width,
        height,
        channels,
        color_space,
        chunks,
        payload,
        pixels,
    })
}

fn next(bytes: &mut impl Iterator<Item = u8>) -> Option<Chunk> {
    let first = bytes.next()?;
    let low = first & 0x3f;
    let signed = |v: u8, bias: i8| v.cast_signed() - bias;
    Some(match first {
        0xfe => Chunk::Rgb(bytes.next()?, bytes.next()?, bytes.next()?),
        0xff => Chunk::Rgba([bytes.next()?, bytes.next()?, bytes.next()?, bytes.next()?]),
        0x00..0x40 => Chunk::Index(low),
        0x40..0x80 => Chunk::Diff(
            signed(low >> 4, 2),
            signed(low >> 2 & 3, 2),
            signed(low & 3, 2),
        ),
        0x80..0xc0 => {
            let second = bytes.next()?;
            Chunk::Luma(
                signed(low, 32),
                signed(second >> 4, 8),
                signed(second & 15, 8),
            )
        }
        _ => Chunk::Run(low + 1),
    })
}

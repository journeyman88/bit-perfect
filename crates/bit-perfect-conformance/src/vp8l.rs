// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! A decoder of lossless WebP written from RFC 9649, without care for speed.
//!
//! It shares no code with the encoder, refuses what the specification does
//! not allow, and tells which tools an image uses.

/// A pixel: alpha, red, green and blue from the high byte.
type Argb = u32;

/// What a bitstream contains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub width: u32,
    pub height: u32,
    /// The hint in the header.
    pub alpha: bool,
    pub pixels: Vec<[u8; 4]>,
    /// In the order of the stream.
    pub transforms: Vec<Transform>,
    /// The color cache of the main image, or 0.
    pub cache_bits: u32,
    /// How many groups of prefix codes the main image uses.
    pub groups: usize,
    /// The repetitions in the main image.
    pub copies: Vec<Copied>,
}

/// A repetition of earlier pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Copied {
    pub length: usize,
    pub distance: usize,
    /// Stored as one of the 120 nearby positions.
    pub nearby: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transform {
    /// The mode of each block.
    Predictor {
        bits: u32,
        modes: Vec<u8>,
    },
    /// Green to red, green to blue and red to blue of each block.
    Color {
        bits: u32,
        blocks: Vec<[u8; 3]>,
    },
    SubtractGreen,
    /// Red, green, blue and alpha.
    Palette(Vec<[u8; 4]>),
}

impl Decoded {
    /// The color table, if there is one.
    pub fn palette(&self) -> Option<&[[u8; 4]]> {
        self.transforms.iter().find_map(|t| match t {
            Transform::Palette(colors) => Some(colors.as_slice()),
            _ => None,
        })
    }
}

/// The chunks of a file, with their names. The sizes must be exact and the
/// padding zero.
pub fn chunks(file: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    let size = |bytes: &[u8]| -> Result<usize, String> {
        let bytes = bytes.first_chunk().ok_or("the file is cut")?;
        usize::try_from(u32::from_le_bytes(*bytes)).map_err(|e| e.to_string())
    };
    if file.get(..4) != Some(b"RIFF") || file.get(8..12) != Some(b"WEBP") {
        return Err("not a WebP file".into());
    }
    if size(&file[4..])? + 8 != file.len() {
        return Err("wrong size of the file".into());
    }
    let mut chunks = Vec::new();
    let mut rest = &file[12..];
    while !rest.is_empty() {
        let name = rest.get(..4).ok_or("cut name")?;
        let length = size(rest.get(4..).ok_or("cut size")?)?;
        let data = rest.get(8..8 + length).ok_or("cut chunk")?;
        rest = &rest[8 + length..];
        if length % 2 == 1 {
            let (padding, after) = rest.split_first().ok_or("no padding")?;
            if *padding != 0 {
                return Err("the padding is not zero".into());
            }
            rest = after;
        }
        chunks.push((String::from_utf8_lossy(name).into_owned(), data));
    }
    Ok(chunks)
}

/// Decodes the content of a `VP8L` chunk, which must have nothing after the
/// image.
pub fn decode(data: &[u8]) -> Result<Decoded, String> {
    let mut reader = Reader { data, position: 0 };
    if reader.read(8)? != 0x2f {
        return Err("wrong signature".into());
    }
    let (width, height) = (reader.read(14)? + 1, reader.read(14)? + 1);
    let alpha = reader.read(1)? == 1;
    if reader.read(3)? != 0 {
        return Err("wrong version".into());
    }
    let mut transforms = Vec::new();
    let mut stored_width = width;
    while reader.read(1)? == 1 {
        let kind = reader.read(2)?;
        let repeated = transforms.iter().any(|t| match t {
            Transform::Predictor { .. } => kind == 0,
            Transform::Color { .. } => kind == 1,
            Transform::SubtractGreen => kind == 2,
            Transform::Palette(_) => kind == 3,
        });
        if repeated {
            return Err("a transform is repeated".into());
        }
        transforms.push(match kind {
            0 | 1 => {
                let bits = reader.read(3)? + 2;
                let (w, h) = (blocks(stored_width, bits), blocks(height, bits));
                let image = entropy_coded(&mut reader, w, h, false)?.pixels;
                if kind == 0 {
                    let modes = image.iter().map(|p| green(*p) & 15).collect();
                    Transform::Predictor { bits, modes }
                } else {
                    let blocks = image.iter().map(|p| {
                        let [_, red_to_blue, green_to_blue, green_to_red] = p.to_be_bytes();
                        [green_to_red, green_to_blue, red_to_blue]
                    });
                    Transform::Color {
                        bits,
                        blocks: blocks.collect(),
                    }
                }
            }
            2 => Transform::SubtractGreen,
            _ => {
                let count = reader.read(8)? + 1;
                let mut last = [0_u8; 4];
                let colors: Vec<[u8; 4]> = entropy_coded(&mut reader, count, 1, false)?
                    .pixels
                    .iter()
                    .map(|p| {
                        let [a, r, g, b] = p.to_be_bytes();
                        for (last, v) in last.iter_mut().zip([r, g, b, a]) {
                            *last = last.wrapping_add(v);
                        }
                        last
                    })
                    .collect();
                stored_width = blocks(stored_width, packing(colors.len()));
                Transform::Palette(colors)
            }
        });
    }
    let main = entropy_coded(&mut reader, stored_width, height, true)?;
    if reader.position.div_ceil(8) != data.len() {
        return Err("there is data after the image".into());
    }
    let mut pixels = main.pixels;
    for transform in transforms.iter().rev() {
        pixels = undo(transform, pixels, stored_width, width);
        if matches!(transform, Transform::Palette(_)) {
            stored_width = width;
        }
    }
    Ok(Decoded {
        width,
        height,
        alpha,
        pixels: pixels
            .iter()
            .map(|p| {
                let [a, r, g, b] = p.to_be_bytes();
                [r, g, b, a]
            })
            .collect(),
        transforms,
        cache_bits: main.cache_bits,
        groups: main.groups,
        copies: main.copies,
    })
}

/// How many pixels are joined in one, as a power of 2.
fn packing(colors: usize) -> u32 {
    match colors {
        0..=2 => 3,
        3..=4 => 2,
        5..=16 => 1,
        _ => 0,
    }
}

fn blocks(size: u32, bits: u32) -> u32 {
    size.div_ceil(1 << bits)
}

fn green(pixel: Argb) -> u8 {
    pixel.to_be_bytes()[2]
}

struct Reader<'a> {
    data: &'a [u8],
    /// In bits.
    position: usize,
}

impl Reader<'_> {
    fn read(&mut self, count: u32) -> Result<u32, String> {
        let mut value = 0;
        for i in 0..count {
            let byte = self.data.get(self.position / 8).ok_or("the data is cut")?;
            value |= u32::from(byte >> (self.position % 8) & 1) << i;
            self.position += 1;
        }
        Ok(value)
    }
}

/// A prefix code: the symbols in the order of their codes.
struct Code {
    /// How many codes have each length.
    counts: [u32; 16],
    symbols: Vec<u32>,
}

impl Code {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let mut counts = [0_u32; 16];
        let mut symbols: Vec<(u8, u32)> = Vec::new();
        for (symbol, &length) in (0..).zip(lengths) {
            if length > 0 {
                counts[usize::from(length)] += 1;
                symbols.push((length, symbol));
            }
        }
        symbols.sort_unstable();
        let symbols: Vec<u32> = symbols.into_iter().map(|(_, symbol)| symbol).collect();
        if symbols.len() == 1 {
            if counts[1] != 1 {
                return Err("a symbol alone must have length 1".into());
            }
            return Ok(Self { counts, symbols });
        }
        let used: u32 = (1..16).map(|n| counts[n] << (15 - n)).sum();
        if used != 1 << 15 {
            return Err("the prefix code is not complete".into());
        }
        Ok(Self { counts, symbols })
    }

    fn read(&self, reader: &mut Reader<'_>) -> Result<u32, String> {
        if let [symbol] = self.symbols[..] {
            return Ok(symbol);
        }
        let (mut code, mut first, mut before) = (0, 0, 0);
        for count in &self.counts[1..] {
            code |= reader.read(1)?;
            if code < first + count {
                return Ok(self.symbols[(before + code - first) as usize]);
            }
            before += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid code".into())
    }
}

fn read_code(reader: &mut Reader<'_>, alphabet: usize) -> Result<Code, String> {
    const ORDER: [usize; 19] = [
        17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    ];
    let mut lengths = vec![0_u8; alphabet.max(256)];
    if reader.read(1)? == 1 {
        let two = reader.read(1)? == 1;
        let bits = if reader.read(1)? == 1 { 8 } else { 1 };
        lengths[reader.read(bits)? as usize] = 1;
        if two {
            lengths[reader.read(8)? as usize] = 1;
        }
    } else {
        let mut first = [0_u8; 19];
        let count = reader.read(4)? as usize + 4;
        for &symbol in &ORDER[..count] {
            first[symbol] = u8::try_from(reader.read(3)?).expect("3 bits");
        }
        let code = Code::new(&first)?;
        let mut left = alphabet;
        if reader.read(1)? == 1 {
            let bits = 2 + 2 * reader.read(3)?;
            left = 2 + reader.read(bits)? as usize;
            if left > alphabet {
                return Err("too many code lengths".into());
            }
        }
        let (mut i, mut previous) = (0, 8);
        while i < alphabet && left > 0 {
            left -= 1;
            let symbol = code.read(reader)?;
            let (length, times) = match symbol {
                16 => (previous, 3 + reader.read(2)?),
                17 => (0, 3 + reader.read(3)?),
                18 => (0, 11 + reader.read(7)?),
                n => (u8::try_from(n).expect("below 16"), 1),
            };
            if length != 0 {
                previous = length;
            }
            let end = i + times as usize;
            lengths
                .get_mut(i..end)
                .filter(|_| end <= alphabet)
                .ok_or("too many code lengths")?
                .fill(length);
            i = end;
        }
    }
    if lengths[alphabet..].iter().any(|&l| l != 0) {
        return Err("a symbol is out of the alphabet".into());
    }
    Code::new(&lengths)
}

struct Coded {
    pixels: Vec<Argb>,
    cache_bits: u32,
    groups: usize,
    copies: Vec<Copied>,
}

/// Reads the number that a length or distance symbol starts.
fn prefixed(reader: &mut Reader<'_>, symbol: u32) -> Result<usize, String> {
    if symbol < 4 {
        return Ok(symbol as usize + 1);
    }
    let extra = (symbol - 2) >> 1;
    let offset = (2 + (symbol & 1)) << extra;
    Ok((offset + reader.read(extra)? + 1) as usize)
}

fn entropy_coded(
    reader: &mut Reader<'_>,
    width: u32,
    height: u32,
    main: bool,
) -> Result<Coded, String> {
    let cache_bits = if reader.read(1)? == 1 {
        reader.read(4)?
    } else {
        0
    };
    if cache_bits > 11 {
        return Err("the color cache is too large".into());
    }
    let mut cache = vec![0; if cache_bits == 0 { 0 } else { 1 << cache_bits }];
    let mut meta = None;
    if main && reader.read(1)? == 1 {
        let bits = reader.read(3)? + 2;
        let image = entropy_coded(reader, blocks(width, bits), blocks(height, bits), false)?;
        let groups: Vec<usize> = image
            .pixels
            .iter()
            .map(|p| (p >> 8 & 0xffff) as usize)
            .collect();
        meta = Some((bits, groups));
    }
    let groups = meta
        .as_ref()
        .map_or(1, |(_, groups)| groups.iter().max().map_or(1, |m| m + 1));
    let mut codes = Vec::new();
    for _ in 0..groups {
        codes.push([
            read_code(reader, 256 + 24 + cache.len())?,
            read_code(reader, 256)?,
            read_code(reader, 256)?,
            read_code(reader, 256)?,
            read_code(reader, 40)?,
        ]);
    }

    let (width, count) = (width as usize, width as usize * height as usize);
    let mut pixels: Vec<Argb> = Vec::with_capacity(count);
    let mut copies = Vec::new();
    let mut cached = 0;
    while pixels.len() < count {
        let (x, y) = (pixels.len() % width, pixels.len() / width);
        let group = meta.as_ref().map_or(0, |(bits, groups)| {
            groups[(y >> bits) * width.div_ceil(1 << bits) + (x >> bits)]
        });
        let [green, red, blue, alpha, distance] = &codes[group];
        let symbol = green.read(reader)?;
        if symbol < 256 {
            let (r, b) = (red.read(reader)?, blue.read(reader)?);
            pixels.push(alpha.read(reader)? << 24 | r << 16 | symbol << 8 | b);
        } else if symbol < 256 + 24 {
            let length = prefixed(reader, symbol - 256)?;
            let symbol = distance.read(reader)?;
            let code = prefixed(reader, symbol)?;
            let distance = match code.checked_sub(121) {
                Some(distance) => distance + 1,
                None => nearby(code, width),
            };
            if distance > pixels.len() || length > count - pixels.len() {
                return Err("a repetition is out of the image".into());
            }
            copies.push(Copied {
                length,
                distance,
                nearby: code <= 120,
            });
            for _ in 0..length {
                pixels.push(pixels[pixels.len() - distance]);
            }
        } else {
            // The cache has every pixel before this one.
            for &pixel in &pixels[cached..] {
                cache[cache_slot(pixel, cache_bits)] = pixel;
            }
            cached = pixels.len();
            pixels.push(cache[symbol as usize - 256 - 24]);
        }
    }
    Ok(Coded {
        pixels,
        cache_bits,
        groups,
        copies,
    })
}

fn cache_slot(pixel: Argb, bits: u32) -> usize {
    (pixel.wrapping_mul(0x1e35_a7bd) >> (32 - bits)) as usize
}

/// The distance of one of the 120 nearby positions. They are sorted by their
/// distance on the plane, as in the table of the specification.
pub fn nearby(code: usize, width: usize) -> usize {
    let (x, y) = NEARBY[code - 1];
    let width = i64::try_from(width).expect("at most 14 bits");
    usize::try_from(i64::from(x) + i64::from(y) * width)
        .unwrap_or(1)
        .max(1)
}

/// Columns to the left and rows up.
#[rustfmt::skip]
static NEARBY: [(i8, i8); 120] = [
    (0, 1), (1, 0), (1, 1), (-1, 1), (0, 2), (2, 0), (1, 2), (-1, 2),
    (2, 1), (-2, 1), (2, 2), (-2, 2), (0, 3), (3, 0), (1, 3), (-1, 3),
    (3, 1), (-3, 1), (2, 3), (-2, 3), (3, 2), (-3, 2), (0, 4), (4, 0),
    (1, 4), (-1, 4), (4, 1), (-4, 1), (3, 3), (-3, 3), (2, 4), (-2, 4),
    (4, 2), (-4, 2), (0, 5), (3, 4), (-3, 4), (4, 3), (-4, 3), (5, 0),
    (1, 5), (-1, 5), (5, 1), (-5, 1), (2, 5), (-2, 5), (5, 2), (-5, 2),
    (4, 4), (-4, 4), (3, 5), (-3, 5), (5, 3), (-5, 3), (0, 6), (6, 0),
    (1, 6), (-1, 6), (6, 1), (-6, 1), (2, 6), (-2, 6), (6, 2), (-6, 2),
    (4, 5), (-4, 5), (5, 4), (-5, 4), (3, 6), (-3, 6), (6, 3), (-6, 3),
    (0, 7), (7, 0), (1, 7), (-1, 7), (5, 5), (-5, 5), (7, 1), (-7, 1),
    (4, 6), (-4, 6), (6, 4), (-6, 4), (2, 7), (-2, 7), (7, 2), (-7, 2),
    (3, 7), (-3, 7), (7, 3), (-7, 3), (5, 6), (-5, 6), (6, 5), (-6, 5),
    (8, 0), (4, 7), (-4, 7), (7, 4), (-7, 4), (8, 1), (8, 2), (6, 6),
    (-6, 6), (8, 3), (5, 7), (-5, 7), (7, 5), (-7, 5), (8, 4), (6, 7),
    (-6, 7), (7, 6), (-7, 6), (8, 5), (7, 7), (-7, 7), (8, 6), (8, 7),
];

fn add(a: Argb, b: Argb) -> Argb {
    let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
    Argb::from_be_bytes([0, 1, 2, 3].map(|i| a[i].wrapping_add(b[i])))
}

/// Applies a function to each channel.
fn each(colors: [Argb; 3], f: impl Fn(i32, i32, i32) -> i32) -> Argb {
    let [a, b, c] = colors.map(Argb::to_be_bytes);
    Argb::from_be_bytes([0, 1, 2, 3].map(|i| {
        let value = f(a[i].into(), b[i].into(), c[i].into());
        u8::try_from(value.clamp(0, 255)).expect("in range")
    }))
}

fn average(a: Argb, b: Argb) -> Argb {
    each([a, b, 0], |a, b, _| (a + b) / 2)
}

/// Adds up the differences of the channels.
fn far(a: Argb, b: Argb) -> i32 {
    let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
    (0..4).map(|i| i32::from(a[i].abs_diff(b[i]))).sum()
}

fn predict(mode: u8, left: Argb, top: Argb, top_right: Argb, top_left: Argb) -> Argb {
    match mode {
        0 | 14 | 15 => 0xff00_0000,
        1 => left,
        2 => top,
        3 => top_right,
        4 => top_left,
        5 => average(average(left, top_right), top),
        6 => average(left, top_left),
        7 => average(left, top),
        8 => average(top_left, top),
        9 => average(top, top_right),
        10 => average(average(left, top_left), average(top, top_right)),
        11 => {
            // The estimate is left + top - top_left: the nearest of the two.
            if far(top, top_left) < far(left, top_left) {
                left
            } else {
                top
            }
        }
        12 => each([left, top, top_left], |l, t, tl| l + t - tl),
        _ => each([average(left, top), top_left, 0], |a, b, _| a + (a - b) / 2),
    }
}

fn undo(transform: &Transform, mut pixels: Vec<Argb>, stored: u32, width: u32) -> Vec<Argb> {
    let w = stored as usize;
    match transform {
        Transform::Predictor { bits, modes } => {
            for i in 0..pixels.len() {
                let (x, y) = (i % w, i / w);
                let prediction = match (x, y) {
                    (0, 0) => 0xff00_0000,
                    (_, 0) => pixels[i - 1],
                    (0, _) => pixels[i - w],
                    _ => {
                        let mode = modes[(y >> bits) * w.div_ceil(1 << bits) + (x >> bits)];
                        // In the last column the top right one is the first
                        // pixel of this row.
                        predict(
                            mode,
                            pixels[i - 1],
                            pixels[i - w],
                            pixels[i - w + 1],
                            pixels[i - w - 1],
                        )
                    }
                };
                pixels[i] = add(pixels[i], prediction);
            }
            pixels
        }
        Transform::Color { bits, blocks } => {
            let delta =
                |t: u8, c: u8| (i32::from(t.cast_signed()) * i32::from(c.cast_signed())) >> 5;
            let shift = |v: u8, d: i32| u8::try_from((i32::from(v) + d) & 255).expect("8 bits");
            for (i, pixel) in pixels.iter_mut().enumerate() {
                let block = ((i / w) >> bits) * w.div_ceil(1 << bits) + ((i % w) >> bits);
                let [green_to_red, green_to_blue, red_to_blue] = blocks[block];
                let [a, r, g, b] = pixel.to_be_bytes();
                let r = shift(r, delta(green_to_red, g));
                let b = shift(b, delta(green_to_blue, g) + delta(red_to_blue, r));
                *pixel = Argb::from_be_bytes([a, r, g, b]);
            }
            pixels
        }
        Transform::SubtractGreen => {
            for pixel in &mut pixels {
                let [a, r, g, b] = pixel.to_be_bytes();
                *pixel = Argb::from_be_bytes([a, r.wrapping_add(g), g, b.wrapping_add(g)]);
            }
            pixels
        }
        Transform::Palette(colors) => {
            let packing = packing(colors.len());
            let depth = 8 >> packing;
            let mut output = Vec::new();
            for row in pixels.chunks(w) {
                for x in 0..width {
                    let joined = u32::from(green(row[(x >> packing) as usize]));
                    let place = x & ((1 << packing) - 1);
                    let index = joined >> (place * depth) & ((1 << depth) - 1);
                    let color = colors.get(index as usize).copied().unwrap_or_default();
                    let [r, g, b, a] = color;
                    output.push(Argb::from_be_bytes([a, r, g, b]));
                }
            }
            output
        }
    }
}

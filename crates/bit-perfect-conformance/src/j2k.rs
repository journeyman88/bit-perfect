// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! A decoder of lossless JPEG 2000 written from the standard (ITU-T T.800),
//! as simple as possible. It is strict: it refuses what the other decoders
//! tolerate, and tells which tools an image uses.
//!
//! It reads only what a lossless encoder of still images needs: one layer,
//! the progression by layer, the integer wavelet and blocks in one segment.

use crate::jpeg2000::Planes;

type Result<T> = std::result::Result<T, String>;

macro_rules! ensure {
    ($condition:expr, $($message:tt)*) => {
        if !$condition {
            return Err(format!($($message)*));
        }
    };
}

/// A position in the data.
struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let end = self.position.checked_add(length);
        let taken = end.and_then(|end| self.data.get(self.position..end));
        self.position += length;
        taken.ok_or_else(|| "the data ends too early".into())
    }

    fn left(&self) -> usize {
        self.data.len() - self.position
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes(bytes.try_into().expect("four bytes")))
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from(self.u32()?) << 32 | u64::from(self.u32()?))
    }
}

// ---------------------------------------------------------------- container

/// What a JP2 file declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jp2 {
    /// The names of the boxes of the file, then of those in the header.
    pub boxes: Vec<String>,
    pub header: Vec<String>,
    pub color: Color,
    pub palette: Option<Vec<[u8; 4]>>,
    pub alpha: bool,
    /// The identifier and the content of each UUID box.
    pub uuids: Vec<([u8; 16], Vec<u8>)>,
    pub codestream: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Color {
    Srgb,
    Gray,
    Profile(Vec<u8>),
}

/// The name and the content of every box.
fn boxes(data: &[u8]) -> Result<Vec<(String, &[u8])>> {
    let mut reader = Reader::new(data);
    let mut boxes = Vec::new();
    while reader.left() > 0 {
        let length = reader.u32()?;
        let name = String::from_utf8_lossy(reader.take(4)?).into_owned();
        let length = match length {
            1 => {
                let length = reader.u64()?;
                ensure!(
                    length > u64::from(u32::MAX),
                    "a long length for a short box"
                );
                length - 16
            }
            2..8 | 0 => return Err(format!("the length of {name} is {length}")),
            _ => u64::from(length) - 8,
        };
        let length = usize::try_from(length).map_err(|e| e.to_string())?;
        boxes.push((name, reader.take(length)?));
    }
    Ok(boxes)
}

/// Reads a JP2 file.
pub fn container(file: &[u8]) -> Result<Jp2> {
    let all = boxes(file)?;
    let names = |list: &[(String, &[u8])]| -> Vec<String> {
        list.iter().map(|(name, _)| name.clone()).collect()
    };
    let start = [("jP  ", &b"\r\n\x87\n"[..]), ("ftyp", b"jp2 \0\0\0\0jp2 ")];
    for (i, (name, content)) in start.into_iter().enumerate() {
        let found = all.get(i).is_some_and(|(n, c)| n == name && *c == content);
        ensure!(found, "{name} is missing or wrong");
    }
    ensure!(all.get(2).is_some_and(|b| b.0 == "jp2h"), "no header");
    let header = boxes(all[2].1)?;
    let mut jp2 = Jp2 {
        boxes: names(&all),
        header: names(&header),
        color: Color::Srgb,
        palette: None,
        alpha: false,
        uuids: Vec::new(),
        codestream: Vec::new(),
    };
    for (name, content) in &all[3..] {
        match name.as_str() {
            "jp2c" if jp2.codestream.is_empty() => jp2.codestream = content.to_vec(),
            "uuid" => {
                let (id, data) = content.split_first_chunk().ok_or("a short UUID box")?;
                jp2.uuids.push((*id, data.to_vec()));
            }
            _ => return Err(format!("unexpected box {name}")),
        }
    }
    let image = inspect(&jp2.codestream)?;
    read_header(&header, &image, &mut jp2)?;
    Ok(jp2)
}

fn read_header(header: &[(String, &[u8])], image: &Header, jp2: &mut Jp2) -> Result<()> {
    let order = ["ihdr", "colr", "pclr", "cmap", "cdef"];
    let mut last = None;
    for (name, _) in header {
        let place = order.iter().position(|n| n == name);
        ensure!(place > last, "unexpected {name} in the header");
        last = place;
    }
    let find = |name: &str| header.iter().find(|(n, _)| n == name).map(|b| b.1);

    let mut ihdr = Reader::new(find("ihdr").ok_or("no ihdr")?);
    ensure!(ihdr.left() == 14, "the length of ihdr is {}", ihdr.left());
    let size = (ihdr.u32()?, ihdr.u32()?);
    ensure!(size == (image.height, image.width), "another size in ihdr");
    let count = ihdr.u16()?;
    ensure!(usize::from(count) == image.components, "components in ihdr");
    ensure!(ihdr.u8()? == image.bit_depth - 1, "bit depth in ihdr");
    ensure!(ihdr.take(3)? == [7, 0, 0], "the end of ihdr");

    let mut channels = image.components;
    ensure!(
        find("pclr").is_some() == find("cmap").is_some(),
        "pclr without cmap"
    );
    if let (Some(pclr), Some(cmap)) = (find("pclr"), find("cmap")) {
        ensure!(channels == 1, "a palette with {channels} components");
        let mut pclr = Reader::new(pclr);
        let entries = pclr.u16()?;
        ensure!((1..=1024).contains(&entries), "{entries} colors");
        ensure!(entries <= 1 << image.bit_depth, "colors without an index");
        channels = pclr.u8()?.into();
        ensure!(channels == 3 || channels == 4, "{channels} columns");
        ensure!(
            pclr.take(channels)?.iter().all(|&b| b == 7),
            "depth of a column"
        );
        let mut palette = Vec::new();
        for _ in 0..entries {
            let mut color = [255; 4];
            color[..channels].copy_from_slice(pclr.take(channels)?);
            palette.push(color);
        }
        ensure!(pclr.left() == 0, "data after the palette");
        jp2.palette = Some(palette);
        let expected: Vec<u8> = (0_u8..4)
            .take(channels)
            .flat_map(|c| [0, 0, 1, c])
            .collect();
        ensure!(cmap == expected, "unexpected cmap");
    }
    if let Some(cdef) = find("cdef") {
        ensure!(channels == 2 || channels == 4, "cdef without alpha");
        let last = u8::try_from(channels).expect("small") - 1;
        let mut expected = vec![0, last + 1];
        for c in 0..last {
            expected.extend([0, c, 0, 0, 0, c + 1]);
        }
        expected.extend([0, last, 0, 1, 0, 0]);
        ensure!(cdef == expected, "unexpected cdef {cdef:?}");
        jp2.alpha = true;
    } else {
        ensure!(
            channels == 1 || channels == 3,
            "{channels} channels without cdef"
        );
    }

    let mut colr = Reader::new(find("colr").ok_or("no colr")?);
    let method = colr.u8()?;
    ensure!(colr.take(2)? == [0, 0], "reserved fields of colr");
    let colors = channels - usize::from(jp2.alpha);
    jp2.color = match method {
        1 => match (colr.u32()?, colors) {
            (16, 3) => Color::Srgb,
            (17, 1) => Color::Gray,
            other => return Err(format!("color space and channels {other:?}")),
        },
        2 => {
            let profile = colr.take(colr.left())?;
            let space = profile.get(16..20).ok_or("a short profile")?;
            ensure!(
                space == if colors == 1 { b"GRAY" } else { b"RGB " },
                "a profile for other colors"
            );
            Color::Profile(profile.to_vec())
        }
        other => return Err(format!("method {other} in colr")),
    };
    ensure!(colr.left() == 0, "data after the color space");
    Ok(())
}

// --------------------------------------------------------------- codestream

/// What the main header declares for the whole image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub width: u32,
    pub height: u32,
    /// Width and height of the tiles.
    pub tile: (u32, u32),
    pub components: usize,
    pub bit_depth: u8,
    pub guard_bits: u8,
    pub comments: usize,
    coding: Coding,
}

/// What the headers say about coding. The markers of a tile replace those of
/// the main header.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Coding {
    color_transform: bool,
    /// For each component.
    styles: Vec<Style>,
    exponents: Vec<Vec<u8>>,
}

/// How a component is coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub levels: u8,
    /// Width and height of the code blocks.
    pub block: (u32, u32),
}

/// How a tile is coded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    pub color_transform: bool,
    pub styles: Vec<Style>,
    /// The blocks that contain something.
    pub blocks: usize,
    /// The bytes of those blocks, without the packet headers.
    pub block_bytes: usize,
}

/// A decoded codestream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub header: Header,
    pub tiles: Vec<Tile>,
    pub components: Vec<Vec<u16>>,
}

const SOC: u16 = 0xff4f;
const SIZ: u16 = 0xff51;
const COD: u16 = 0xff52;
const COC: u16 = 0xff53;
const QCD: u16 = 0xff5c;
const QCC: u16 = 0xff5d;
const COM: u16 = 0xff64;
const SOT: u16 = 0xff90;
const SOD: u16 = 0xff93;
const EOC: u16 = 0xffd9;

fn read_style(reader: &mut Reader<'_>) -> Result<Style> {
    let levels = reader.u8()?;
    ensure!(levels <= 32, "{levels} levels");
    let (x, y) = (reader.u8()?, reader.u8()?);
    ensure!(
        x <= 8 && y <= 8 && x + y <= 8,
        "blocks of 2^{x}+2 by 2^{y}+2"
    );
    let mode = reader.u8()?;
    ensure!(mode == 0, "mode {mode} of the blocks");
    ensure!(reader.u8()? == 1, "not the integer wavelet");
    Ok(Style {
        levels,
        block: (4 << x, 4 << y),
    })
}

/// Reads the markers of a header that are about coding: COD, QCD, and those
/// of single components, COC and QCC. `seen` has the markers before it.
fn read_coding(
    marker: u16,
    segment: &mut Reader<'_>,
    coding: &mut Coding,
    guard_bits: &mut u8,
    seen: &mut Vec<(u16, u8)>,
) -> Result<()> {
    let component = match marker {
        COC | QCC => segment.u8()?,
        _ => 0,
    };
    ensure!(
        !seen.contains(&(marker, component)),
        "{marker:x} is repeated"
    );
    let own = |m: &(u16, u8)| (marker, m.0) == (COD, COC) || (marker, m.0) == (QCD, QCC);
    ensure!(
        !seen.iter().any(own),
        "{marker:x} after those of components"
    );
    seen.push((marker, component));
    let component = usize::from(component);
    ensure!(
        component < coding.styles.len(),
        "a marker of component {component}"
    );
    match marker {
        COD => {
            ensure!(segment.left() == 10, "the length of COD");
            ensure!(
                segment.take(4)? == [0, 0, 0, 1],
                "precincts, order or layers"
            );
            coding.color_transform = match segment.u8()? {
                0 => false,
                1 if coding.styles.len() >= 3 => true,
                other => return Err(format!("color transform {other}")),
            };
            coding.styles.fill(read_style(segment)?);
        }
        COC => {
            ensure!(segment.left() == 6, "the length of COC");
            ensure!(segment.u8()? == 0, "precincts in COC");
            coding.styles[component] = read_style(segment)?;
        }
        _ => {
            let style = segment.u8()?;
            ensure!(style & 31 == 0, "quantization");
            ensure!(*guard_bits == 0 || *guard_bits == style >> 5, "guard bits");
            *guard_bits = style >> 5;
            let exponents = segment.take(segment.left())?;
            ensure!(exponents.iter().all(|e| e & 7 == 0), "reserved bits in QCD");
            let exponents: Vec<u8> = exponents.iter().map(|e| e >> 3).collect();
            if marker == QCD {
                coding.exponents.fill(exponents);
            } else {
                coding.exponents[component] = exponents;
            }
        }
    }
    Ok(())
}

impl Coding {
    /// The standard allows more exponents than the bands of a component, but
    /// some decoders do not.
    fn check(&self) -> Result<()> {
        for (style, exponents) in self.styles.iter().zip(&self.exponents) {
            let bands = 3 * usize::from(style.levels) + 1;
            ensure!(exponents.len() == bands, "{} exponents", exponents.len());
        }
        Ok(())
    }
}

/// Reads the main header, up to the first tile.
fn main_header(reader: &mut Reader<'_>) -> Result<Header> {
    ensure!(reader.u16()? == SOC, "no SOC");
    ensure!(reader.u16()? == SIZ, "no SIZ");
    let length = usize::from(reader.u16()?);
    ensure!(length >= 41, "the length of SIZ is {length}");
    let mut siz = Reader::new(reader.take(length - 2)?);
    ensure!(siz.u16()? == 0, "capabilities in SIZ");
    let (width, height) = (siz.u32()?, siz.u32()?);
    ensure!(siz.u64()? == 0, "the image does not start at 0");
    let tile = (siz.u32()?, siz.u32()?);
    ensure!(siz.u64()? == 0, "the tiles do not start at 0");
    ensure!(
        width > 0 && height > 0 && tile.0 > 0 && tile.1 > 0,
        "a side is 0"
    );
    let components = usize::from(siz.u16()?);
    ensure!(
        siz.left() == 3 * components && components > 0,
        "components in SIZ"
    );
    let first = siz.take(3)?;
    ensure!(
        first[0] < 38 && first[1..] == [1, 1],
        "a component is {first:?}"
    );
    for _ in 1..components {
        ensure!(siz.take(3)? == first, "components of different forms");
    }
    let mut header = Header {
        width,
        height,
        tile,
        components,
        bit_depth: first[0] + 1,
        guard_bits: 0,
        comments: 0,
        coding: Coding {
            color_transform: false,
            styles: vec![
                Style {
                    levels: 33,
                    block: (0, 0)
                };
                components
            ],
            exponents: vec![Vec::new(); components],
        },
    };
    let mut seen = Vec::new();
    loop {
        let marker = reader.u16()?;
        if marker == SOT {
            break;
        }
        let length = usize::from(reader.u16()?);
        let mut segment = Reader::new(reader.take(length.max(2) - 2)?);
        match marker {
            COD | COC | QCD | QCC => read_coding(
                marker,
                &mut segment,
                &mut header.coding,
                &mut header.guard_bits,
                &mut seen,
            )?,
            COM => header.comments += 1,
            other => return Err(format!("unexpected marker {other:x}")),
        }
    }
    reader.position -= 2;
    for marker in [COD, QCD] {
        ensure!(seen.contains(&(marker, 0)), "no {marker:x}");
    }
    header.coding.check()?;
    Ok(header)
}

/// Reads only the main header of a codestream.
pub fn inspect(data: &[u8]) -> Result<Header> {
    main_header(&mut Reader::new(data))
}

/// A rectangle, from the first to the second corner, excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl Area {
    fn width(self) -> usize {
        (self.x1 - self.x0) as usize
    }

    fn height(self) -> usize {
        (self.y1 - self.y0) as usize
    }

    fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    /// The samples of this area that belong to a band: the corner of each
    /// sample is divided by 2^`level`, after removing the offset of the band
    /// (equation B-15).
    fn band(self, level: u32, (dx, dy): (u32, u32)) -> Self {
        let scale = |v: u32, offset: u32| {
            let offset = if level == 0 {
                0
            } else {
                u64::from(offset) << (level - 1)
            };
            let value = u64::from(v).saturating_sub(offset);
            u32::try_from(value.div_ceil(1 << level)).expect("smaller than before")
        };
        Self {
            x0: scale(self.x0, dx),
            y0: scale(self.y0, dy),
            x1: scale(self.x1, dx),
            y1: scale(self.y1, dy),
        }
    }

    /// The parts of this area in a grid, in rows.
    fn split(self, (width, height): (u32, u32)) -> Vec<Vec<Self>> {
        if self.is_empty() {
            return Vec::new();
        }
        let cells = |from: u32, to: u32, size: u32| {
            (from / size..to.div_ceil(size)).map(move |i| {
                let start = u64::from(i) * u64::from(size);
                let end = (start + u64::from(size)).min(to.into());
                let start = u32::try_from(start).expect("inside");
                (start.max(from), u32::try_from(end).expect("inside"))
            })
        };
        cells(self.y0, self.y1, height)
            .map(|(y0, y1)| {
                cells(self.x0, self.x1, width)
                    .map(|(x0, x1)| Self { x0, y0, x1, y1 })
                    .collect()
            })
            .collect()
    }
}

/// Decodes a codestream.
pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut reader = Reader::new(data);
    let header = main_header(&mut reader)?;
    let image = Area {
        x0: 0,
        y0: 0,
        x1: header.width,
        y1: header.height,
    };
    let count = header.width as usize * header.height as usize;
    let mut components = vec![vec![0; count]; header.components];
    let mut tiles = Vec::new();
    for (index, area) in image.split(header.tile).into_iter().flatten().enumerate() {
        let start = reader.position;
        ensure!(reader.u16()? == SOT, "tile {index} does not start with SOT");
        ensure!(reader.u16()? == 10, "the length of SOT");
        ensure!(usize::from(reader.u16()?) == index, "tiles out of order");
        let length = reader.u32()? as usize;
        ensure!(reader.take(2)? == [0, 1], "tile {index} has several parts");
        let last = u64::from(area.x1) == header.width.into() && area.y1 == header.height;
        let end = match length {
            0 if last => data.len() - 2,
            _ => start + length,
        };
        ensure!(end + 2 <= data.len(), "tile {index} is too long");

        let mut coding = header.coding.clone();
        let mut guard_bits = header.guard_bits;
        let mut seen = Vec::new();
        loop {
            match reader.u16()? {
                SOD => break,
                marker @ (COD | COC | QCD | QCC) => {
                    let length = usize::from(reader.u16()?);
                    let mut segment = Reader::new(reader.take(length.max(2) - 2)?);
                    read_coding(
                        marker,
                        &mut segment,
                        &mut coding,
                        &mut guard_bits,
                        &mut seen,
                    )?;
                }
                other => return Err(format!("unexpected marker {other:x} in a tile")),
            }
        }
        coding.check()?;
        ensure!(
            reader.position <= end,
            "the header of tile {index} is too long"
        );
        let mut tile = Tile {
            color_transform: coding.color_transform,
            styles: coding.styles,
            blocks: 0,
            block_bytes: 0,
        };
        let mut body = Reader::new(&data[reader.position..end]);
        let planes = decode_tile(&mut body, &header, &coding.exponents, &mut tile, area)
            .map_err(|e| format!("tile {index}: {e}"))?;
        ensure!(body.left() == 0, "{} bytes after tile {index}", body.left());
        reader.position = end;
        store(&planes, &header, &tile, area, &mut components)?;
        tiles.push(tile);
    }
    ensure!(reader.u16()? == EOC, "no EOC");
    ensure!(reader.left() == 0, "data after EOC");
    Ok(Decoded {
        header,
        tiles,
        components,
    })
}

impl Decoded {
    pub fn planes(self) -> Planes {
        let planes = Planes {
            width: self.header.width,
            height: self.header.height,
            bit_depth: self.header.bit_depth,
            components: self.components,
            alpha: Vec::new(),
        };
        planes.assume_alpha()
    }
}

/// Undoes the color transform and the level shift.
fn store(
    planes: &[Vec<i32>],
    header: &Header,
    tile: &Tile,
    area: Area,
    components: &mut [Vec<u16>],
) -> Result<()> {
    let half = 1_i32 << (header.bit_depth - 1);
    for i in 0..area.width() * area.height() {
        let mut values: Vec<i32> = planes.iter().map(|plane| plane[i]).collect();
        if tile.color_transform {
            let (y, u, v) = (values[0], values[1], values[2]);
            let green = y - ((u + v) >> 2);
            (values[0], values[1], values[2]) = (v + green, green, u + green);
        }
        let x = area.x0 as usize + i % area.width();
        let y = area.y0 as usize + i / area.width();
        for (component, value) in components.iter_mut().zip(values) {
            let value = u16::try_from(value + half).map_err(|e| e.to_string())?;
            ensure!(
                u32::from(value) >> header.bit_depth == 0,
                "a sample is too large"
            );
            component[y * header.width as usize + x] = value;
        }
    }
    Ok(())
}

/// The bands of each resolution: offset of the first sample, and orientation.
const LOW: [((u32, u32), Orientation); 1] = [((0, 0), Orientation::Low)];
const DETAILS: [((u32, u32), Orientation); 3] = [
    ((1, 0), Orientation::Horizontal),
    ((0, 1), Orientation::Low),
    ((1, 1), Orientation::Diagonal),
];

/// Which contexts a band uses: those of LL and LH, of HL, or of HH.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Low,
    Horizontal,
    Diagonal,
}

struct Band {
    area: Area,
    orientation: Orientation,
    /// The most planes of a block (equation E-2).
    planes: u8,
    data: Vec<i32>,
}

fn decode_tile(
    body: &mut Reader<'_>,
    header: &Header,
    exponents: &[Vec<u8>],
    tile: &mut Tile,
    area: Area,
) -> Result<Vec<Vec<i32>>> {
    // For each component, the bands of each resolution.
    let mut components: Vec<Vec<Vec<Band>>> = Vec::new();
    for (style, exponents) in tile.styles.iter().zip(exponents) {
        let mut resolutions = Vec::new();
        for r in 0..=u32::from(style.levels) {
            let (level, bands) = match r {
                0 => (u32::from(style.levels), &LOW[..]),
                _ => (u32::from(style.levels) - r + 1, &DETAILS[..]),
            };
            let mut list = Vec::new();
            for (i, &(offset, orientation)) in bands.iter().enumerate() {
                let index = if r == 0 { 0 } else { 3 * r as usize - 2 + i };
                let exponent = exponents[index];
                let area = area.band(level, offset);
                let size = if area.is_empty() {
                    0
                } else {
                    area.width() * area.height()
                };
                list.push(Band {
                    area,
                    orientation,
                    planes: header.guard_bits + exponent - 1,
                    data: vec![0; size],
                });
            }
            resolutions.push(list);
        }
        components.push(resolutions);
    }

    let most = tile
        .styles
        .iter()
        .map(|s| s.levels)
        .max()
        .expect("components");
    for r in 0..=usize::from(most) {
        for (component, &style) in components.iter_mut().zip(&tile.styles) {
            let Some(bands) = component.get_mut(r) else {
                continue;
            };
            // Precincts of 2^15 samples, the largest. They divide the
            // resolution, so each band has half of their side.
            let level = u32::from(style.levels) - u32::try_from(r).expect("small");
            let resolution = area.band(level, (0, 0));
            for precinct in resolution.split((1 << 15, 1 << 15)).into_iter().flatten() {
                read_packet(
                    body,
                    bands,
                    precinct,
                    r > 0,
                    style,
                    &mut tile.blocks,
                    &mut tile.block_bytes,
                )?;
            }
        }
    }

    let mut planes = Vec::new();
    for (mut resolutions, style) in components.into_iter().zip(&tile.styles) {
        let mut low = resolutions.remove(0).remove(0).data;
        for (r, bands) in (1_u32..).zip(resolutions) {
            let target = area.band(u32::from(style.levels) - r, (0, 0));
            low = synthesize(&low, &bands, target);
        }
        planes.push(low);
    }
    Ok(planes)
}

/// Bits of a packet header: after a byte 0xFF, the next has only seven.
struct HeaderBits<'r, 'a> {
    reader: &'r mut Reader<'a>,
    byte: u8,
    left: u32,
}

impl HeaderBits<'_, '_> {
    fn bit(&mut self) -> Result<u32> {
        if self.left == 0 {
            let stuffed = self.byte == 0xff;
            self.byte = self.reader.u8()?;
            ensure!(!stuffed || self.byte < 0x80, "a marker in a packet header");
            self.left = if stuffed { 7 } else { 8 };
        }
        self.left -= 1;
        Ok(u32::from(self.byte >> self.left & 1))
    }

    fn bits(&mut self, count: u32) -> Result<u32> {
        (0..count).try_fold(0, |value, _| Ok(value << 1 | self.bit()?))
    }

    fn finish(mut self) -> Result<()> {
        while self.left > 0 {
            ensure!(self.bit()? == 0, "the padding of a packet header");
        }
        if self.byte == 0xff {
            ensure!(
                self.reader.u8()? == 0,
                "no zero after 0xFF in a packet header"
            );
        }
        Ok(())
    }
}

/// A tag tree (B.10.2), from the leaves to the root.
struct TagTree {
    /// Width of each level, and for each node the least value possible and
    /// if it is final.
    levels: Vec<(usize, Vec<(u32, bool)>)>,
}

impl TagTree {
    fn new(mut width: usize, mut height: usize) -> Self {
        let mut levels = vec![(width, vec![(0, false); width * height])];
        while width * height > 1 {
            (width, height) = (width.div_ceil(2), height.div_ceil(2));
            levels.push((width, vec![(0, false); width * height]));
        }
        Self { levels }
    }

    /// The value of a leaf, if it is less than `limit`.
    fn read(
        &mut self,
        bits: &mut HeaderBits<'_, '_>,
        (x, y): (usize, usize),
        limit: u32,
    ) -> Result<Option<u32>> {
        let mut least = 0;
        for (level, (width, nodes)) in self.levels.iter_mut().enumerate().rev() {
            let (value, done) = &mut nodes[(y >> level) * *width + (x >> level)];
            *value = least.max(*value);
            while !*done && *value < limit {
                if bits.bit()? == 1 {
                    *done = true;
                } else {
                    *value += 1;
                }
            }
            least = *value;
            if !*done {
                return Ok(None);
            }
        }
        Ok((least < limit).then_some(least))
    }
}

#[allow(clippy::too_many_arguments)]
fn read_packet(
    body: &mut Reader<'_>,
    bands: &mut [Band],
    precinct: Area,
    details: bool,
    style: Style,
    blocks: &mut usize,
    block_bytes: &mut usize,
) -> Result<()> {
    let mut bits = HeaderBits {
        reader: body,
        byte: 0,
        left: 0,
    };
    let mut found = Vec::new();
    if bits.bit()? == 1 {
        for (index, band) in bands.iter().enumerate() {
            // The part of the band in the precinct.
            let (cell, half) = if details { (1 << 14, 1) } else { (1 << 15, 0) };
            let grid = |v: u32| v >> 15 << 15 >> half;
            let (x0, y0) = (grid(precinct.x0), grid(precinct.y0));
            let part = Area {
                x0: band.area.x0.max(x0),
                y0: band.area.y0.max(y0),
                x1: band.area.x1.min(x0 + cell),
                y1: band.area.y1.min(y0 + cell),
            };
            let rows = part.split(style.block);
            let width = rows.first().map_or(0, Vec::len);
            let mut inclusion = TagTree::new(width, rows.len());
            let mut missing = TagTree::new(width, rows.len());
            for (y, row) in rows.iter().enumerate() {
                for (x, &block) in row.iter().enumerate() {
                    if inclusion.read(&mut bits, (x, y), 1)?.is_none() {
                        continue;
                    }
                    let empty = missing
                        .read(&mut bits, (x, y), 40)?
                        .ok_or("too many empty planes")?;
                    ensure!(empty < band.planes.into(), "{empty} empty planes");
                    let passes = read_passes(&mut bits)?;
                    let mut length_bits = 3;
                    while bits.bit()? == 1 {
                        length_bits += 1;
                    }
                    let length = bits.bits(length_bits + passes.ilog2())?;
                    let planes = u32::from(band.planes) - empty;
                    ensure!(
                        passes == 3 * planes - 2,
                        "{passes} passes for {planes} planes"
                    );
                    found.push((index, block, planes, length as usize));
                }
            }
        }
    }
    bits.finish()?;
    for (index, area, planes, length) in found {
        let data = body.take(length)?;
        ensure!(data.last() != Some(&0xff), "a block ends with 0xFF");
        for pair in data.windows(2) {
            ensure!(pair[0] != 0xff || pair[1] < 0x90, "a marker in a block");
        }
        *blocks += 1;
        *block_bytes += length;
        let band = &mut bands[index];
        let size = (area.width(), area.height());
        let values = decode_block(data, size, band.orientation, planes);
        let width = band.area.width();
        let x = (area.x0 - band.area.x0) as usize;
        for (row, values) in values.chunks_exact(size.0).enumerate() {
            let start = ((area.y0 - band.area.y0) as usize + row) * width + x;
            band.data[start..start + size.0].copy_from_slice(values);
        }
    }
    Ok(())
}

/// Table B.4.
fn read_passes(bits: &mut HeaderBits<'_, '_>) -> Result<u32> {
    for (count, first) in [(1, 1), (1, 2)] {
        if bits.bits(count)? == 0 {
            return Ok(first);
        }
    }
    let value = bits.bits(2)?;
    if value < 3 {
        return Ok(3 + value);
    }
    let value = bits.bits(5)?;
    if value < 31 {
        return Ok(6 + value);
    }
    Ok(37 + bits.bits(7)?)
}

/// Puts the bands together and undoes one level of the wavelet (F.3).
fn synthesize(low: &[i32], bands: &[Band], target: Area) -> Vec<i32> {
    if target.is_empty() {
        return Vec::new();
    }
    let (width, height) = (target.width(), target.height());
    let mut data = vec![0; width * height];
    let mut sources = [
        low.iter(),
        bands[0].data.iter(),
        bands[1].data.iter(),
        bands[2].data.iter(),
    ];
    for y in 0..height {
        for x in 0..width {
            let odd = |start: u32, i: usize| (start as usize + i) % 2;
            let band = 2 * odd(target.y0, y) + odd(target.x0, x);
            data[y * width + x] = *sources[band].next().expect("the bands have this size");
        }
    }
    for row in data.chunks_exact_mut(width) {
        synthesize_line(row, target.x0 % 2 == 1);
    }
    for x in 0..width {
        let mut column: Vec<i32> = data.iter().skip(x).step_by(width).copied().collect();
        synthesize_line(&mut column, target.y0 % 2 == 1);
        for (y, value) in column.into_iter().enumerate() {
            data[y * width + x] = value;
        }
    }
    data
}

/// Equations F-5 and F-6. `odd` tells if the first position is odd.
fn synthesize_line(line: &mut [i32], odd: bool) {
    if line.len() == 1 {
        if odd {
            line[0] /= 2;
        }
        return;
    }
    let last = line.len() - 1;
    let near = |line: &[i32], i: usize| {
        let before = if i == 0 { 1 } else { i - 1 };
        let after = if i == last { last - 1 } else { i + 1 };
        line[before] + line[after]
    };
    for i in (usize::from(odd)..=last).step_by(2) {
        line[i] -= (near(line, i) + 2) >> 2;
    }
    for i in (usize::from(!odd)..=last).step_by(2) {
        line[i] += near(line, i) >> 1;
    }
}

// ------------------------------------------------------------------- blocks

/// Table C.2: probability, next state after the more and the less probable
/// symbol, and if the symbols are swapped.
const STATES: [(u32, u8, u8, bool); 47] = [
    (0x5601, 1, 1, true),
    (0x3401, 2, 6, false),
    (0x1801, 3, 9, false),
    (0x0ac1, 4, 12, false),
    (0x0521, 5, 29, false),
    (0x0221, 38, 33, false),
    (0x5601, 7, 6, true),
    (0x5401, 8, 14, false),
    (0x4801, 9, 14, false),
    (0x3801, 10, 14, false),
    (0x3001, 11, 17, false),
    (0x2401, 12, 18, false),
    (0x1c01, 13, 20, false),
    (0x1601, 29, 21, false),
    (0x5601, 15, 14, true),
    (0x5401, 16, 14, false),
    (0x5101, 17, 15, false),
    (0x4801, 18, 16, false),
    (0x3801, 19, 17, false),
    (0x3401, 20, 18, false),
    (0x3001, 21, 19, false),
    (0x2801, 22, 19, false),
    (0x2401, 23, 20, false),
    (0x2201, 24, 21, false),
    (0x1c01, 25, 22, false),
    (0x1801, 26, 23, false),
    (0x1601, 27, 24, false),
    (0x1401, 28, 25, false),
    (0x1201, 29, 26, false),
    (0x1101, 30, 27, false),
    (0x0ac1, 31, 28, false),
    (0x09c1, 32, 29, false),
    (0x08a1, 33, 30, false),
    (0x0521, 34, 31, false),
    (0x0441, 35, 32, false),
    (0x02a1, 36, 33, false),
    (0x0221, 37, 34, false),
    (0x0141, 38, 35, false),
    (0x0111, 39, 36, false),
    (0x0085, 40, 37, false),
    (0x0049, 41, 38, false),
    (0x0025, 42, 39, false),
    (0x0015, 43, 40, false),
    (0x0009, 44, 41, false),
    (0x0005, 45, 42, false),
    (0x0001, 45, 43, false),
    (0x5601, 46, 46, false),
];

/// The arithmetic decoder of C.3, with its contexts.
pub struct MqDecoder<'a> {
    data: &'a [u8],
    position: usize,
    c: u32,
    a: u32,
    count: u32,
    /// State and more probable symbol of each context.
    contexts: [(u8, u32); 19],
}

impl<'a> MqDecoder<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let mut contexts = [(0, 0); 19];
        contexts[0].0 = 4;
        contexts[RUN].0 = 3;
        contexts[UNIFORM].0 = 46;
        let mut decoder = Self {
            data,
            position: 0,
            c: 0,
            a: 0x8000,
            count: 0,
            contexts,
        };
        decoder.c = decoder.byte(0) << 16;
        decoder.byte_in();
        decoder.c <<= 7;
        decoder.count -= 7;
        decoder
    }

    /// The decoder sees 0xFF after the end.
    fn byte(&self, position: usize) -> u32 {
        self.data.get(position).copied().unwrap_or(0xff).into()
    }

    fn byte_in(&mut self) {
        let next = self.byte(self.position + 1);
        if self.byte(self.position) == 0xff {
            if next > 0x8f {
                self.c += 0xff00;
                self.count = 8;
            } else {
                self.position += 1;
                self.c += next << 9;
                self.count = 7;
            }
        } else {
            self.position += 1;
            self.c += next << 8;
            self.count = 8;
        }
    }

    pub fn decode(&mut self, context: usize) -> u32 {
        let (state, symbol) = self.contexts[context];
        let (probability, next_more, next_less, swap) = STATES[usize::from(state)];
        self.a -= probability;
        // Both exchanges of figures C.16 and C.17.
        let less = if self.c >> 16 < probability {
            let less = self.a >= probability;
            self.a = probability;
            less
        } else {
            self.c -= probability << 16;
            if self.a & 0x8000 != 0 {
                return symbol;
            }
            self.a < probability
        };
        self.contexts[context] = if less {
            (next_less, if swap { 1 - symbol } else { symbol })
        } else {
            (next_more, symbol)
        };
        while self.a & 0x8000 == 0 {
            if self.count == 0 {
                self.byte_in();
            }
            self.a <<= 1;
            self.c <<= 1;
            self.count -= 1;
        }
        if less { 1 - symbol } else { symbol }
    }
}

const RUN: usize = 17;
const UNIFORM: usize = 18;

/// The coefficients of a block while it is decoded.
struct Block<'a> {
    width: usize,
    height: usize,
    orientation: Orientation,
    mq: MqDecoder<'a>,
    magnitude: Vec<u32>,
    negative: Vec<bool>,
    refined: Vec<bool>,
    visited: Vec<bool>,
}

/// Decodes a block (annex D) of `planes` planes, all of them present.
pub fn decode_block(
    data: &[u8],
    (width, height): (usize, usize),
    orientation: Orientation,
    planes: u32,
) -> Vec<i32> {
    let count = width * height;
    let mut block = Block {
        width,
        height,
        orientation,
        mq: MqDecoder::new(data),
        magnitude: vec![0; count],
        negative: vec![false; count],
        refined: vec![false; count],
        visited: vec![false; count],
    };
    for plane in (0..planes).rev() {
        if plane + 1 < planes {
            block.propagate(plane);
            block.refine(plane);
        }
        block.clean_up(plane);
        block.visited.fill(false);
    }
    let signed = |(&magnitude, &negative): (&u32, &bool)| {
        let value = i32::try_from(magnitude).expect("at most 31 planes");
        if negative { -value } else { value }
    };
    block
        .magnitude
        .iter()
        .zip(&block.negative)
        .map(signed)
        .collect()
}

impl Block<'_> {
    /// The positions in the order of the standard: columns of four samples.
    fn scan(&self) -> Vec<(usize, usize)> {
        let mut positions = Vec::new();
        for top in (0..self.height).step_by(4) {
            for x in 0..self.width {
                positions.extend((top..self.height.min(top + 4)).map(|y| (x, y)));
            }
        }
        positions
    }

    /// 0 if the neighbor is not significant or outside, or else its sign.
    fn neighbor(&self, (x, y): (usize, usize), (dx, dy): (i32, i32)) -> i32 {
        let x = i32::try_from(x).expect("small") + dx;
        let y = i32::try_from(y).expect("small") + dy;
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return 0;
        };
        if x >= self.width || y >= self.height || self.magnitude[y * self.width + x] == 0 {
            return 0;
        }
        if self.negative[y * self.width + x] {
            -1
        } else {
            1
        }
    }

    /// How many horizontal, vertical and diagonal neighbors are significant.
    fn counts(&self, at: (usize, usize)) -> (i32, i32, i32) {
        let count = |list: &[(i32, i32)]| list.iter().map(|&d| self.neighbor(at, d).abs()).sum();
        (
            count(&[(-1, 0), (1, 0)]),
            count(&[(0, -1), (0, 1)]),
            count(&[(-1, -1), (1, -1), (-1, 1), (1, 1)]),
        )
    }

    /// Table D.1.
    fn zero_context(&self, at: (usize, usize)) -> usize {
        let (h, v, d) = self.counts(at);
        let (h, v) = match self.orientation {
            Orientation::Horizontal => (v, h),
            _ => (h, v),
        };
        if self.orientation == Orientation::Diagonal {
            return match (d, h + v) {
                (3.., _) => 8,
                (2, 1..) => 7,
                (2, _) => 6,
                (1, 2..) => 5,
                (1, 1) => 4,
                (1, _) => 3,
                (_, 2..) => 2,
                (_, 1) => 1,
                _ => 0,
            };
        }
        match (h, v, d) {
            (2, _, _) => 8,
            (1, 1.., _) => 7,
            (1, _, 1..) => 6,
            (1, _, _) => 5,
            (_, 2, _) => 4,
            (_, 1, _) => 3,
            (_, _, 2..) => 2,
            (_, _, 1) => 1,
            _ => 0,
        }
    }

    /// Tables D.2 and D.3.
    fn read_sign(&mut self, at: (usize, usize), plane: u32) {
        let side = |a, b| (self.neighbor(at, a) + self.neighbor(at, b)).clamp(-1, 1);
        let h = side((-1, 0), (1, 0));
        let v = side((0, -1), (0, 1));
        let (context, flip) = match (h, v) {
            (1, 1) => (13, 0),
            (1, 0) => (12, 0),
            (1, _) => (11, 0),
            (0, 1) => (10, 0),
            (0, 0) => (9, 0),
            (0, _) => (10, 1),
            (_, 1) => (11, 1),
            (_, 0) => (12, 1),
            _ => (13, 1),
        };
        let i = at.1 * self.width + at.0;
        self.negative[i] = self.mq.decode(context) ^ flip == 1;
        self.magnitude[i] = 1 << plane;
    }

    fn propagate(&mut self, plane: u32) {
        for at in self.scan() {
            let i = at.1 * self.width + at.0;
            let context = self.zero_context(at);
            if self.magnitude[i] == 0 && context > 0 {
                if self.mq.decode(context) == 1 {
                    self.read_sign(at, plane);
                }
                self.visited[i] = true;
            }
        }
    }

    fn refine(&mut self, plane: u32) {
        for at in self.scan() {
            let i = at.1 * self.width + at.0;
            if self.magnitude[i] == 0 || self.visited[i] {
                continue;
            }
            let context = match self.counts(at) {
                _ if self.refined[i] => 16,
                (0, 0, 0) => 14,
                _ => 15,
            };
            self.magnitude[i] |= self.mq.decode(context) << plane;
            self.refined[i] = true;
        }
    }

    fn clean_up(&mut self, plane: u32) {
        let mut skip = 0;
        for at in self.scan() {
            let (x, y) = at;
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let i = y * self.width + x;
            if y % 4 == 0 && y + 4 <= self.height {
                let free = (y..y + 4).all(|y| {
                    let i = y * self.width + x;
                    self.magnitude[i] == 0 && !self.visited[i] && self.zero_context((x, y)) == 0
                });
                if free {
                    if self.mq.decode(RUN) == 0 {
                        skip = 3;
                        continue;
                    }
                    let first = self.mq.decode(UNIFORM) << 1 | self.mq.decode(UNIFORM);
                    let first = first as usize;
                    self.read_sign((x, y + first), plane);
                    // The rest of the column is coded as usual.
                    for y in y + first + 1..y + 4 {
                        self.clean_one((x, y), plane);
                    }
                    skip = 3;
                    continue;
                }
            }
            if self.magnitude[i] == 0 && !self.visited[i] {
                self.clean_one(at, plane);
            }
        }
    }

    fn clean_one(&mut self, at: (usize, usize), plane: u32) {
        let context = self.zero_context(at);
        if self.mq.decode(context) == 1 {
            self.read_sign(at, plane);
        }
    }
}

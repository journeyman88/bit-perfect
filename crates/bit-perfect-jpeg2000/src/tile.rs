// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! A tile: the coding of its components and the choice of their settings.

use bit_perfect_core::primitives::parallel;

use crate::coder::Orientation;
use crate::packet::{BlockSize, code_band, packets};
use crate::wavelet::{Plane, analyze};

/// How a component is coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub levels: u8,
    pub block: BlockSize,
}

/// What to try for every tile.
#[derive(Debug, Clone, Copy)]
pub struct Work {
    /// Numbers of wavelet levels, from the most.
    pub levels: &'static [u8],
    pub blocks: &'static [BlockSize],
    /// Try also without the color transform.
    pub direct_colors: bool,
}

/// Properties of the whole image.
#[derive(Debug, Clone, Copy)]
pub struct Depth {
    pub bit_depth: u8,
    pub guard_bits: u8,
}

impl Depth {
    /// The exponents of table E.1 for the bands LL, HL, LH and HH.
    pub fn exponents(self) -> [u8; 4] {
        [0, 1, 1, 2].map(|gain| self.bit_depth + gain)
    }
}

/// A block has more planes than the guard bits allow.
#[derive(Debug, PartialEq, Eq)]
pub struct TooFewGuardBits;

/// A component coded in several ways that share most of the work.
struct Coded {
    block: BlockSize,
    /// For each number of levels, the packets of the low frequencies.
    low: Vec<(u8, Vec<u8>)>,
    /// The packets of the details of each level, from the first.
    details: Vec<Vec<u8>>,
}

impl Coded {
    fn size(&self, levels: u8) -> Option<usize> {
        let (_, low) = self.low.iter().find(|(l, _)| *l == levels)?;
        let details = self.details[..usize::from(levels)].iter();
        Some(low.len() + details.map(Vec::len).sum::<usize>())
    }

    /// The packets of each resolution, from the lowest.
    fn packets(&self, levels: u8) -> Vec<&[u8]> {
        let low = self.low.iter().find(|(l, _)| *l == levels);
        let (_, low) = low.expect("only the levels tried are chosen");
        let details = &self.details[..usize::from(levels)];
        std::iter::once(low)
            .chain(details.iter().rev())
            .map(Vec::as_slice)
            .collect()
    }
}

/// Codes a component with each number of levels. The details of a level are
/// the same whatever comes after, so they are coded once.
fn code(
    plane: &Plane,
    levels: &[u8],
    block: BlockSize,
    depth: Depth,
    single_thread: bool,
) -> Result<Coded, TooFewGuardBits> {
    let max_planes = depth.exponents().map(|e| depth.guard_bits + e - 1);
    let position = |plane: &Plane| (plane.x0, plane.y0, plane.width, plane.height);
    let mut coded = Coded {
        block,
        low: Vec::new(),
        details: Vec::new(),
    };
    let most = levels.iter().copied().max().unwrap_or(0);
    let mut analyzed;
    let mut current = plane;
    for level in 0..=most {
        if levels.contains(&level) {
            let low = Orientation::Low;
            let band = code_band(current, low, max_planes[0], block, single_thread);
            if band.overflows() {
                return Err(TooFewGuardBits);
            }
            coded
                .low
                .push((level, packets(&[band], position(current), block)));
        }
        if level == most {
            break;
        }
        let [low, hl, lh, hh] = analyze(current, single_thread);
        let details = [
            (hl, Orientation::Horizontal, max_planes[1]),
            (lh, Orientation::Low, max_planes[2]),
            (hh, Orientation::Diagonal, max_planes[3]),
        ];
        let bands = parallel::map(&details, single_thread, |(plane, orientation, most)| {
            code_band(plane, *orientation, *most, block, single_thread)
        });
        if bands.iter().any(crate::packet::Band::overflows) {
            return Err(TooFewGuardBits);
        }
        coded
            .details
            .push(packets(&bands, position(current), block));
        analyzed = low;
        current = &analyzed;
    }
    Ok(coded)
}

impl Style {
    /// The bytes of the markers that a component needs if the header before
    /// it declares another style: COC, and QCC if the levels differ.
    fn own_cost(self, declared: Self) -> usize {
        if self == declared {
            0
        } else if self.levels == declared.levels {
            11
        } else {
            18 + 3 * usize::from(self.levels)
        }
    }
}

/// The settings of a tile, or those that the main header declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub color_transform: bool,
    /// What a header of its own declares for every component.
    pub style: Style,
    /// What each component has in the end.
    pub components: Vec<Style>,
}

/// How a tile declares its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declaration {
    /// Only the components that differ from the main header, if any.
    Differences,
    /// Everything: COD and QCD, and then the components that differ.
    Whole,
}

/// The reversible color transform (G.2): luminance, and the differences of
/// blue and of red from green.
fn transform_colors(colors: &[Plane]) -> Vec<Plane> {
    let [red, green, blue] = [0, 1, 2].map(|i: usize| colors[i].data.iter());
    let mut planes = [(); 3].map(|()| Vec::with_capacity(colors[0].data.len()));
    for ((&r, &g), &b) in red.zip(green).zip(blue) {
        planes[0].push((r + 2_i32 * g + b) >> 2_u32);
        planes[1].push(b - g);
        planes[2].push(r - g);
    }
    planes
        .into_iter()
        .map(|data| Plane { data, ..colors[0] })
        .collect()
}

/// A tile coded in every way to try.
pub struct Tile {
    /// With and without the color transform: the planes of the components.
    sets: Vec<(bool, Vec<usize>)>,
    /// For each plane, one item for each block size.
    planes: Vec<Vec<Coded>>,
    styles: Vec<Style>,
}

/// Codes a tile in every way.
pub fn encode(
    mut planes: Vec<Plane>,
    work: &Work,
    depth: Depth,
    single_thread: bool,
) -> Result<Tile, TooFewGuardBits> {
    let side = planes[0].width.max(planes[0].height);
    let mut levels: Vec<u8> = work
        .levels
        .iter()
        .copied()
        .filter(|&l| u32::from(l) <= side.ilog2())
        .collect();
    if levels.is_empty() {
        // As many as possible.
        levels.push(side.ilog2().to_le_bytes()[0]);
    }
    let count = planes.len();
    let mut sets = Vec::new();
    let mut used = 0..count;
    if count >= 3 {
        planes.extend(transform_colors(&planes));
        // Alpha, if any, stays as it is.
        sets.push((true, (count..count + 3).chain(3..count).collect()));
        used.end += 3;
        if work.direct_colors {
            sets.push((false, (0..count).collect()));
        } else {
            used.start = 3;
        }
    } else {
        sets.push((false, (0..count).collect()));
    }
    let jobs: Vec<(usize, BlockSize)> = used
        .flat_map(|i| work.blocks.iter().map(move |&block| (i, block)))
        .collect();
    let coded = parallel::map(&jobs, single_thread, |&(i, block)| {
        code(&planes[i], &levels, block, depth, single_thread)
    });
    let mut ways: Vec<Vec<Coded>> = planes.iter().map(|_| Vec::new()).collect();
    for ((i, _), coded) in jobs.into_iter().zip(coded) {
        ways[i].push(coded?);
    }
    Ok(Tile {
        sets,
        planes: ways,
        styles: work
            .blocks
            .iter()
            .flat_map(|&block| levels.iter().map(move |&levels| Style { levels, block }))
            .collect(),
    })
}

impl Tile {
    fn size(&self, plane: usize, style: Style) -> usize {
        let way = self.planes[plane].iter().find(|w| w.block == style.block);
        way.and_then(|way| way.size(style.levels))
            .expect("every style was tried")
    }

    /// The best style for each component, when the header before declares
    /// `declared`, and the bytes of the markers and packets.
    fn choose_components(
        &self,
        transform: bool,
        planes: &[usize],
        declared: &[Style],
    ) -> (usize, Vec<Style>) {
        let best = |component: usize, levels: Option<u8>| -> (usize, Style) {
            let declared = declared[component];
            let cost = |style: Style| {
                (
                    self.size(planes[component], style) + style.own_cost(declared),
                    style,
                )
            };
            // On a tie, what is declared, and then the first.
            let own = Some(declared).filter(|style| self.styles.contains(style));
            own.into_iter()
                .chain(self.styles.iter().copied())
                .filter(|style| levels.is_none_or(|levels| style.levels == levels))
                .map(cost)
                .min_by_key(|(cost, _)| *cost)
                .expect("there is always a style")
        };
        let colors = if transform { 3 } else { 0 };
        let mut chosen = Vec::new();
        if transform {
            // The standard allows the colors to have different levels also
            // after the transform, but OpenJPEG refuses those files.
            let mut levels: Vec<u8> = vec![declared[0].levels];
            levels.extend(self.styles.iter().map(|style| style.levels));
            levels.retain(|&l| self.styles.iter().any(|style| style.levels == l));
            let each = |levels: u8| -> Vec<(usize, Style)> {
                (0..colors).map(|c| best(c, Some(levels))).collect()
            };
            let ways = levels.into_iter().map(each);
            let total = |way: &Vec<(usize, Style)>| way.iter().map(|(cost, _)| cost).sum::<usize>();
            chosen = ways.min_by_key(total).expect("there is always a level");
        }
        chosen.extend((colors..planes.len()).map(|c| best(c, None)));
        let total = chosen.iter().map(|(cost, _)| cost).sum();
        (total, chosen.into_iter().map(|(_, style)| style).collect())
    }

    /// The smallest settings, given those of the main header if they are
    /// already known, with how to declare them and the bytes of the markers
    /// and packets.
    pub fn choose(&self, main: Option<&Settings>) -> (usize, Settings, Declaration) {
        let mut ways = Vec::new();
        if let Some(main) = main
            && let Some((transform, planes)) =
                self.sets.iter().find(|(t, _)| *t == main.color_transform)
        {
            let declared = &main.components;
            let (cost, components) = self.choose_components(*transform, planes, declared);
            let settings = Settings {
                color_transform: *transform,
                style: main.style,
                components,
            };
            ways.push((cost, settings, Declaration::Differences));
        }
        for (transform, planes) in &self.sets {
            for &style in &self.styles {
                let declared = vec![style; planes.len()];
                let (cost, components) = self.choose_components(*transform, planes, &declared);
                // The main header always has its markers.
                let markers = 20 + 3 * usize::from(style.levels);
                let settings = Settings {
                    color_transform: *transform,
                    style,
                    components,
                };
                let cost = cost + if main.is_some() { markers } else { 0 };
                ways.push((cost, settings, Declaration::Whole));
            }
        }
        let best = ways.into_iter().min_by_key(|(cost, ..)| *cost);
        best.expect("there is always a style")
    }

    /// The packets, in the order of the progression: every component of the
    /// lowest resolution, then of the next.
    pub fn packets(&self, settings: &Settings) -> Vec<&[u8]> {
        let set = self
            .sets
            .iter()
            .find(|(t, _)| *t == settings.color_transform);
        let (_, planes) = set.expect("only what was tried is chosen");
        let components: Vec<Vec<&[u8]>> = planes
            .iter()
            .zip(&settings.components)
            .map(|(&plane, style)| {
                let way = self.planes[plane].iter().find(|w| w.block == style.block);
                let way = way.expect("only what was tried is chosen");
                way.packets(style.levels)
            })
            .collect();
        let most = components.iter().map(Vec::len).max().unwrap_or(0);
        (0..most)
            .flat_map(|r| components.iter().filter_map(move |packets| packets.get(r)))
            .copied()
            .collect()
    }
}

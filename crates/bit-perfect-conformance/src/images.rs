// SPDX-License-Identifier: Apache-2.0

//! The images the encoders are tested on, generated with integer arithmetic
//! so that they are the same on every platform.

use bit_perfect_core::{ChannelLayout, ImageView, Samples};

/// Samples with their own storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SampleBuf {
    U8(Vec<u8>),
    U16(Vec<u16>),
}

/// An image with its own storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub layout: ChannelLayout,
    pub samples: SampleBuf,
}

impl Image {
    /// Panics if the number of samples is wrong.
    pub fn view(&self) -> ImageView<'_> {
        let samples = match &self.samples {
            SampleBuf::U8(samples) => Samples::U8(samples),
            SampleBuf::U16(samples) => Samples::U16(samples),
        };
        ImageView::new(self.width, self.height, self.layout, samples).expect("valid image")
    }

    /// Every pixel as 16-bit RGBA: the form in which images stored in
    /// different ways are compared. Every conversion to it is exact.
    pub fn rgba16(&self) -> Vec<[u16; 4]> {
        let wide: Vec<u16> = match &self.samples {
            SampleBuf::U8(samples) => samples.iter().map(|&v| u16::from(v) * 257).collect(),
            SampleBuf::U16(samples) => samples.clone(),
        };
        wide.chunks_exact(usize::from(self.layout.channels()))
            .map(|p| match self.layout {
                ChannelLayout::Gray => [p[0], p[0], p[0], u16::MAX],
                ChannelLayout::GrayAlpha => [p[0], p[0], p[0], p[1]],
                ChannelLayout::Rgb => [p[0], p[1], p[2], u16::MAX],
                ChannelLayout::Rgba => [p[0], p[1], p[2], p[3]],
            })
            .collect()
    }

    /// True if 8 bits per sample store the image exactly.
    pub fn fits_8_bits(&self) -> bool {
        match &self.samples {
            SampleBuf::U8(_) => true,
            SampleBuf::U16(samples) => samples.iter().all(|v| v % 257 == 0),
        }
    }
}

/// A test image.
#[derive(Debug, Clone)]
pub struct TestImage {
    /// Unique, and used in the golden files.
    pub name: String,
    pub image: Image,
    /// Test it with every effort and preset, not only with some.
    pub every_option: bool,
}

/// What an image looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pattern {
    Flat,
    TwoColors,
    FewColors,
    Gradient,
    Noise,
}

/// What its alpha looks like. Every kind keeps different colors under the
/// transparent pixels, if the pattern has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alpha {
    Opaque,
    Binary,
    Smooth,
}

const PATTERNS: [(Pattern, &str); 5] = [
    (Pattern::Flat, "flat"),
    (Pattern::TwoColors, "two"),
    (Pattern::FewColors, "few"),
    (Pattern::Gradient, "gradient"),
    (Pattern::Noise, "noise"),
];

const ALPHAS: [(Alpha, &str); 3] = [
    (Alpha::Opaque, "opaque"),
    (Alpha::Binary, "binary"),
    (Alpha::Smooth, "smooth"),
];

const LAYOUTS: [(ChannelLayout, &str); 4] = [
    (ChannelLayout::Gray, "gray"),
    (ChannelLayout::GrayAlpha, "graya"),
    (ChannelLayout::Rgb, "rgb"),
    (ChannelLayout::Rgba, "rgba"),
];

/// How samples are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Depth {
    Eight,
    Sixteen,
    /// 16 bits that can be reduced to 8 exactly.
    SixteenExact,
}

/// Every test image, always in the same order.
pub fn all() -> Vec<TestImage> {
    let mut images = Vec::new();
    for (layout, layout_name) in LAYOUTS {
        for (depth, bits) in [(Depth::Eight, "8"), (Depth::Sixteen, "16")] {
            let format = format!("{layout_name}{bits}");
            for (pattern, pattern_name) in PATTERNS {
                for (alpha, alpha_name) in ALPHAS {
                    if !layout.has_alpha() && alpha != Alpha::Opaque {
                        continue;
                    }
                    images.push(TestImage {
                        name: format!("{format}-{pattern_name}-{alpha_name}-33x17"),
                        image: generate(33, 17, layout, depth, pattern, alpha),
                        every_option: format == "rgba8" && alpha == Alpha::Binary,
                    });
                }
            }
            for (width, height) in [(1, 1), (1, 37), (37, 1)] {
                images.push(TestImage {
                    name: format!("{format}-noise-binary-{width}x{height}"),
                    image: generate(width, height, layout, depth, Pattern::Noise, Alpha::Binary),
                    every_option: false,
                });
            }
        }
        images.push(TestImage {
            name: format!("{layout_name}16-exact-33x17"),
            image: generate(
                33,
                17,
                layout,
                Depth::SixteenExact,
                Pattern::Noise,
                Alpha::Smooth,
            ),
            every_option: false,
        });
    }
    for (pattern, pattern_name) in PATTERNS {
        images.push(TestImage {
            name: format!("rgb8-onlygray-{pattern_name}-33x17"),
            image: only_gray(33, 17, pattern),
            every_option: false,
        });
        images.push(TestImage {
            name: format!("rgba8-{pattern_name}-smooth-300x200"),
            image: generate(
                300,
                200,
                ChannelLayout::Rgba,
                Depth::Eight,
                pattern,
                Alpha::Smooth,
            ),
            every_option: false,
        });
    }
    images
}

/// An RGB image whose pixels are all gray.
fn only_gray(width: u32, height: u32, pattern: Pattern) -> Image {
    let gray = generate(
        width,
        height,
        ChannelLayout::Gray,
        Depth::Eight,
        pattern,
        Alpha::Opaque,
    );
    let SampleBuf::U8(samples) = gray.samples else {
        unreachable!("8 bits were requested");
    };
    Image {
        layout: ChannelLayout::Rgb,
        samples: SampleBuf::U8(samples.iter().flat_map(|&v| [v; 3]).collect()),
        ..gray
    }
}

fn generate(
    width: u32,
    height: u32,
    layout: ChannelLayout,
    depth: Depth,
    pattern: Pattern,
    alpha: Alpha,
) -> Image {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let colors: Vec<[u16; 3]> = (0..16)
        .map(|_| [random.next_u16(), random.next_u16(), random.next_u16()])
        .collect();
    let mut samples = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let [r, g, b] = match pattern {
                Pattern::Flat => colors[0],
                Pattern::TwoColors => colors[((x / 3 + y / 2) % 2) as usize],
                Pattern::FewColors => colors[((x / 4 + y / 3 * 5) % 16) as usize],
                Pattern::Gradient => [
                    ramp(x, width),
                    ramp(y, height),
                    ramp(x + y, width + height - 1),
                ],
                Pattern::Noise => [random.next_u16(), random.next_u16(), random.next_u16()],
            };
            let a = match alpha {
                Alpha::Opaque => u16::MAX,
                Alpha::Binary => u16::MAX * u16::from((x / 2 + y / 5) % 3 != 0),
                Alpha::Smooth => ramp(width - 1 - x + y, width + height - 1),
            };
            match layout {
                ChannelLayout::Gray => samples.push(r),
                ChannelLayout::GrayAlpha => samples.extend([r, a]),
                ChannelLayout::Rgb => samples.extend([r, g, b]),
                ChannelLayout::Rgba => samples.extend([r, g, b, a]),
            }
        }
    }
    let high = |v: &u16| v.to_be_bytes()[0];
    let samples = match depth {
        Depth::Eight => SampleBuf::U8(samples.iter().map(high).collect()),
        Depth::Sixteen => SampleBuf::U16(samples),
        Depth::SixteenExact => {
            SampleBuf::U16(samples.iter().map(|v| u16::from(high(v)) * 257).collect())
        }
    };
    Image {
        width,
        height,
        layout,
        samples,
    }
}

/// From 0 for `i` = 0 to 65535 for `i` = `count` - 1.
fn ramp(i: u32, count: u32) -> u16 {
    let value = u64::from(i) * 65535 / u64::from(count - 1).max(1);
    u16::try_from(value).expect("i is below count")
}

/// SplitMix64.
pub(crate) struct Random(pub(crate) u64);

impl Random {
    pub(crate) fn next_u16(&mut self) -> u16 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let [a, b, ..] = (z ^ (z >> 31)).to_be_bytes();
        u16::from_be_bytes([a, b])
    }
}

## Context

This is the first real encoder. `bit-perfect-core` offers the interface, the
palette, the parallel helper and the zlib compressor; the conformance kit runs
the general checks.

PNG is used for very different images: photographs and scans, also with 16 bits
per sample; digital paintings; screenshots, diagrams and icons; masks and maps
with one channel; textures. No kind is more important than the others, so the
defaults must be good for all of them, and presets serve those who know more.

## Goals / Non-Goals

**Goals:**
- Small files at high effort, speed at low effort, good defaults.
- Full control of the stored form for those who need it, and no choice required
  from the others.

**Non-Goals:**
- Writing APNG. Animations deserve a common interface, which must suit WebP too,
  and will have a change of their own. Until then the payload and its layout are
  enough to build the chunks.
- Interlacing, which makes files larger.
- Free text (`tEXt`), creation time and other informative chunks.
- A cleaning mode that changes the color of transparent pixels: it is not
  lossless.

## Decisions

### Steps

1. **Analysis** of the pixels, once: depth, gray, alpha, transparent color,
   distinct colors up to 256.
2. **Forms**: the color types and depths that store the image exactly, limited by
   the imposed type or by the profile.
3. **Filtering** of each form with the strategies of the effort and preset.
4. **Trial** compression of the candidates at a low effort.
5. **Final** compression of the best ones at the requested effort.

Steps 3 to 5 run in parallel with the helper of core. Rows are filtered from the
original pixels, not from other filtered rows, so groups of rows are independent
too.

### Forms

The form with the fewest bits per pixel usually wins. Those that can compete with
it are a palette against gray or direct colors with a similar depth, for example
8-bit indices against 8-bit gray. Low efforts take the first by a fixed order of
preference; from the middle efforts on, up to two or three are tried.

A palette chosen by the encoder has the non-opaque colors first, because `tRNS`
can stop at the last of them. Within the two groups, the orders tried are first
appearance, which suits flat graphics, and brightness, which makes neighboring
indices similar and filters useful. A requested palette keeps its order.

### Filters

| Strategy | Choice for each row |
|---|---|
| Fixed | the same filter for every row |
| Smallest sum | least sum of the absolute values of the bytes, as signed |
| Entropy | least estimated size of the bytes of the row, with the fixed-point costs of core |
| Pairs | fewest distinct pairs of neighboring bytes |

For indices and for depths below 8 bits the strategy without filters is always
among the candidates, since it usually wins.

| Effort | Strategies tried |
|---|---|
| 0-1 | one, by form: none for indices, a fixed filter for the others |
| 2-4 | one adaptive strategy, or none for indices |
| 5-6 | a few |
| 7-9 | all those of the preset, with more forms compressed at full effort |

`Photo` favors entropy and smallest sum and gives up palettes early; `Graphics`
favors no filter, pairs and the orders of the palette; `Picture` is between them;
`Generic` tries the most different strategies. The exact lists are chosen by
measurement, recorded here, and fixed by the golden hashes.

The trial compression answers the question left open by the DEFLATE change: a
separate size estimate is not needed, because low efforts are fast enough.

### Imposed color type

```rust
pub enum PngColor { Auto, Indexed(Palette), Gray8, GrayAlpha8, Rgb8, Rgba8, Gray16, GrayAlpha16, Rgb16, Rgba16 }

PngEncoder::new().with_color(PngColor::Rgba8)
PngEncoder::new().with_palette(palette) // the same as with_color(PngColor::Indexed(palette))
```

An imposed type is useful when the reader is limited or the form must be known in
advance: hardware and simple decoders that accept one type, containers such as
PDF that describe the samples by themselves, images that must share a header.

One setting instead of two, so that a palette and a fixed type cannot contradict
each other. This closes the question left open by `core-api` about APNG frames
with more than 256 colors.

A fixed type never uses a transparent color, which would depend on the pixels. An
image that does not fit gives the new error
`EncodeError::ColorTypeMismatch { x, y, reason }`; a color missing from a palette
keeps its own error.

Depths below 8 bits cannot be imposed except through a palette: a palette of
grays gives the same data.

### Metadata

The color space of a profile is at a fixed position in its header (bytes 16 to
19) and decides the types allowed, as the PNG specification requires. The profile
is compressed at the requested effort. Its name, which is mandatory, is always
`ICC profile`.

XMP is not compressed, as its specification recommends for programs that look for
it without decoding the file.

### Density and color space

They are settings of `PngEncoder` and not common metadata, since WebP has neither.

```rust
PngEncoder::new()
    .with_density(PixelDensity::per_inch(300)?)
    .with_color_space(ColorSpace::Srgb(RenderingIntent::Perceptual))
    .with_color_space(ColorSpace::Cicp { primaries: 9, transfer: 16, full_range: true })
```

Nothing is declared by default: claiming sRGB for samples of unknown origin would
be an invention of the encoder. The density in pixels per inch is converted with
integers: an inch is exactly 0.0254 meters, so the result is
(ppi × 10000 + 127) / 254, rounded down.

With `sRGB` some encoders also write `gAMA` and `cHRM`, for old readers. They are
left out: they add nothing for readers that know `sRGB`.

### Chunks

The order is `IHDR`, `cICP`, `iCCP` or `sRGB`, `PLTE`, `tRNS`, `pHYs`, `eXIf`, `iTXt`, `IDAT`, `IEND`. The
image data is one `IDAT` up to the limit of the format, 2^31 - 1 bytes, and is
split beyond it. CRC-32 is written here, with tables built at compile time: it is
short, and no dependency is needed.

### Verification

- The conformance kit, with `png` and `lodepng` as independent decoders.
- For each reduction, an image that allows it and one that misses it by a single
  pixel.
- The chunks of the files, read by a small parser in the tests that checks order
  and CRC.
- Metadata read by the `png` crate.
- An APNG assembled in the tests from two payloads and read by the `png` crate.
- The example `compare_png`, which prints size and time of every effort and
  preset, of the `png` crate and of `oxipng`. It also accepts PNG files from the
  command line, because the images of the repository are all generated. Tuning
  needs real photographs, scans, paintings and graphics, in similar amounts.

Approaching `oxipng` is an aim to measure, not a requirement.

## Risks / Trade-offs

- [Candidates multiply memory, as each is a filtered copy of the image] → only
  the best are kept after the trial, and their number is limited by the effort.
- [Tuning on generated images] → the comparison tool reads real files; before the
  hashes are recorded it must run on real images of every kind the presets name,
  so that none is favored.
- [The kit runs hundreds of cases, slow at effort 9] → its images are small; the
  time of the tests is checked before closing the change.
- [Trial compression at low effort may discard the best candidate] → high efforts
  compress more than one at full effort.

## Open Questions

- The exact candidates of each effort and preset, to be settled with the
  comparison tool.
- Whether to offer a function that writes the header chunks from a layout, for
  those who embed payloads.

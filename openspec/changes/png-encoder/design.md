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

The trial answers the question left open by the DEFLATE change: a separate size
estimate is not needed, because low efforts are fast enough.

Steps 3 to 5 run in parallel with the helper of core. Rows are filtered from the
original pixels, not from other filtered rows, so groups of rows are independent
too. The groups have a fixed size, so what a strategy remembers of the rows
before does not depend on the threads.

Images whose rows take at most 64 KiB skip the trial: it says little about them,
and compressing every candidate completely is cheap.

A candidate is only a form and the filter of each row. The filtered copy is made
when it is compressed and dropped right after, so the memory does not grow with
the number of candidates.

### Forms

Forms are ordered by the size they would have if compression halved the pixels
but not the palette; on a tie, the form without a palette comes first. So a small
image does not get a palette that costs more than it saves. Low efforts take the
first form; from the middle efforts on, up to three are tried: no palette, and a
palette in two orders.

A palette chosen by the encoder has the non-opaque colors first, because `tRNS`
can stop at the last of them. Within the two groups, the orders tried are first
appearance, which suits flat graphics, and brightness, which makes neighboring
indices similar and filters useful. A requested palette keeps its order.

A transparent gray level is used below 8 bits too. Pillow and LodePNG show those
pixels as opaque, but the form is valid, and libpng, the reference, and the `png`
crate read it. Whoever writes for limited readers can impose a color type.

### Filters

| Strategy | Choice for each row |
|---|---|
| None | no filter |
| Sum | least sum of the absolute values of the bytes, as signed |
| Entropy | least estimated size of the bytes of the row, with the fixed-point costs of core |
| Pairs | fewest distinct pairs of neighboring bytes |
| Repetitions | least estimated size after removing what the rows already chosen contain |

"Repetitions" was not in the first version of this design. It walks the row with
a hash table of the last rows, as a fast compressor would: each repetition costs
the logarithm of its distance, and the other bytes their entropy. Two variants
count repetitions from three or from four bytes: the first is better on noisy
images, the second on repeated areas. Each of them alone gives smaller files than
trying all the other strategies together, and beats compressing each candidate
row with a real compressor, which takes longer.

With them, these additions gained less than 0.1% and were left out: the other
fixed filters, the entropy of pairs, and costs estimated over many rows.

The filters of the other forms, for each effort and preset:

| Effort | Generic | Photo | Picture | Graphics |
|---|---|---|---|---|
| 0 | sum | sum | sum | sum |
| 1 | entropy | entropy | entropy | entropy |
| 2 | pairs | pairs | pairs | none, pairs |
| 3-4 | none, pairs | pairs | pairs | none, pairs |
| 5-6 | none, rep. 3 | rep. 3 | rep. 4 | none, rep. 4 |
| 7-8 | none, rep. 3, rep. 4 | rep. 3, rep. 4 | rep. 3, rep. 4 | none, rep. 3, rep. 4 |
| 9 | all | all but none | all but none | all |

For palettes and for less than 8 bits per sample:

| | Orders | Filters |
|---|---|---|
| Below the threshold | first appearance (`Photo`: brightness) | none (`Photo`: sum) |
| From the threshold | both | none, sum |
| From effort 7, if above the threshold | both | none, sum, rep. 3 |

The threshold is effort 3 for `Graphics`, 5 for `Generic` and `Picture`, 8 for
`Photo`. The trial runs at effort 1, and at effort 3 for effort 9. One candidate
is compressed completely up to effort 7, two at effort 8 and three at effort 9.

### Measurements

Thousands of bytes on the real images of `docs/tuning-images.md`, preset
`Generic`, on a processor with 16 threads. libpng and the `png` crate, here with
adaptive filters, use one thread.

| | graphics | painting | photo | photo16 | scan | texture | total | seconds |
|---|---|---|---|---|---|---|---|---|
| libpng 1 | 9576 | 32771 | 23687 | 7672 | 7769 | 5415 | 86890 | 2.84 |
| libpng 6 | 8627 | 28436 | 23266 | 7355 | 7845 | 4680 | 80209 | 12.66 |
| libpng 9 | 8476 | 27823 | 23162 | 7355 | 7754 | 4623 | 79192 | 54.53 |
| png fastest | 10186 | 30678 | 25951 | 8176 | 9021 | 5068 | 89081 | 0.31 |
| png 9 | 8241 | 28504 | 22983 | 7545 | 7175 | 4786 | 79233 | 52.34 |
| oxipng 2 | 6993 | 24997 | 21747 | 7241 | 6462 | 4143 | 71583 | 20.01 |
| oxipng 4 | 6924 | 24830 | 21659 | 7240 | 6432 | 4130 | 71214 | 37.68 |
| oxipng 6 | 6910 | 24794 | 21549 | 7240 | 6354 | 4120 | 70966 | 83.58 |
| effort 0 | 7711 | 25789 | 22663 | 7323 | 7005 | 4328 | 74818 | 0.77 |
| effort 1 | 7616 | 25780 | 22492 | 7272 | 6897 | 4316 | 74374 | 0.93 |
| effort 2 | 7511 | 25795 | 22346 | 7256 | 6813 | 4324 | 74046 | 1.01 |
| effort 3 | 7262 | 25742 | 22312 | 7255 | 6778 | 4307 | 73658 | 2.25 |
| effort 4 | 7240 | 25697 | 22276 | 7254 | 6750 | 4284 | 73501 | 2.45 |
| effort 5 | 7048 | 25056 | 21638 | 7240 | 6434 | 4184 | 71600 | 4.77 |
| effort 6 | 6984 | 24873 | 21539 | 7240 | 6368 | 4142 | 71145 | 6.09 |
| effort 7 | 6964 | 24805 | 21530 | 7237 | 6365 | 4134 | 71035 | 8.59 |
| effort 8 | 6924 | 24717 | 21514 | 7236 | 6337 | 4118 | 70847 | 18.51 |
| effort 9 | 6872 | 24665 | 21504 | 7234 | 6330 | 4103 | 70709 | 41.79 |

With one thread, efforts 1, 2, 5, 6 and 7 take 4, 4, 26, 33 and 44 seconds.

The presets mostly save time: at effort 5, `Photo` takes a fifth less than
`Generic` on this collection with the same size on photographs, `Picture` gives
the smallest paintings and `Graphics` the smallest graphics. Only three of the
images have at most 256 colors and come from a palette, so the choices about
palettes are the least tested.

### Change to DEFLATE

The same filtered rows were up to 8% larger than with libdeflate at its highest
level on some photographs and scans. Matches of three bytes were looked for only
within 4096 bytes, in a table so small that most were overwritten. Now they are
looked for in the whole window, with 2^18 entries: up to 10% less on those
images, at the same speed. The costs assumed for the first pass of the optimal
parser now favor short matches too.

The greedy and lazy parsers decide on each match only once, and took some that
cost more than the literals they replaced. That made 16-bit photographs, whose
low bytes are noise, 2% larger than with libpng. Now the parser estimates the
cost of every symbol from the tokens it has just chosen, updates it every 1024
tokens, and takes a match only if it costs less than its literals. On the real
images the files are 2 to 4% smaller, and the 16-bit photographs are smaller
than with libpng at every effort. DEFLATE is 15 to 20% slower at the efforts
that use these parsers.

The optimal parser used to start at effort 7, which left a gap of 2.4% between
efforts 6 and 7. Now efforts 5 and 6 use it too, with fewer candidates; effort 5
makes only one pass, on the whole segment. With one thread, on the real images:

| | Before: thousands of bytes | seconds | Now: thousands of bytes | seconds |
|---|---|---|---|---|
| effort 5 | 72988 | 18.4 | 71600 | 25.7 |
| effort 6 | 72761 | 31.2 | 71145 | 33.1 |

Effort 6 no longer tries a second variant of "repetitions": with this parser it
gained less than 0.1%, for a quarter more time. DEFLATE alone slows down much
more, from 87 to 18 MB/s at effort 5 on the benchmark data; in a PNG the time
spent on filters hides most of it.

Efforts 5 to 7 make at most one pass on each block, too few to correct the
assumed costs, so they start from the tokens of the lazy parser: at effort 7,
0.5% less in the same time. At effort 9 the same start gives slightly larger
files, so efforts 8 and 9 keep the assumed costs.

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

- The conformance kit, with libpng and `png` as independent decoders. LodePNG is
  not used, because of the transparent gray levels.
  A warning of libpng counts as an error.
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

Approaching `oxipng` was an aim to measure, not a requirement. At effort 9 the
files are smaller than those of its highest level.

## Risks / Trade-offs

- [Each form is a copy of the image in memory] → at most three, and the filtered
  copies exist only while they are compressed.
- [Tuning on generated images] → the comparison tool reads real files; before the
  hashes are recorded it must run on real images of every kind the presets name,
  so that none is favored.
- [The kit runs hundreds of cases, slow at effort 9] → its images are small; the
  time of the tests is checked before closing the change.
- [Trial compression at low effort may discard the best candidate] → high efforts
  compress more than one at full effort.

## Open Questions

- Whether to offer a function that writes the header chunks from a layout, for
  those who embed payloads.

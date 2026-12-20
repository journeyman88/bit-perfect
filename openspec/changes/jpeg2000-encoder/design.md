## Context

`bit-perfect-core` offers the interface, the palette, the parallel helper, access to the
source pixels, the set of distinct colors and the checks on metadata. Its Huffman codes
and its writer of bits do not serve here: JPEG 2000 has an arithmetic coder of its own.

How Part 1 compresses without loss:

1. the image may be divided into tiles, which are independent;
2. red, green and blue may become one luminance and two differences (reversible color
   transform, RCT);
3. each component is split by the integer 5/3 wavelet, zero or more times, into a small
   image and bands of details;
4. each band is cut into code blocks, coded on their own: bit plane by bit plane, in
   three passes, with an adaptive binary arithmetic coder (MQ);
5. packets collect the blocks, with headers that give lengths and empty planes.

There is no search for repetitions, so graphics compress worse than in PNG or WebP. What
is left to the encoder is the choice of the settings.

### First measurements

OpenJPEG 2.5 without loss on the 71 real images of `docs/tuning-images.md`, in thousands
of bytes, with our PNG encoder at effort 9 for comparison:

| | graphics | painting | photo | photo16 | scan | texture | total |
|---|---|---|---|---|---|---|---|
| default: 5 levels, 64×64 | 9531 | 24190 | 16937 | 6495 | 5597 | 4029 | 66779 |
| no levels | 9375 | 29626 | 20476 | 7521 | 6030 | 5071 | 78099 |
| 1 level | 9466 | 25215 | 17463 | 6659 | 5671 | 4230 | 68704 |
| 2 levels | 9494 | 24400 | 17027 | 6515 | 5606 | 4050 | 67092 |
| blocks of 32×32 | 9789 | 24667 | 17192 | 6524 | 5684 | 4111 | 67968 |
| no RCT | 14060 | 26937 | 22941 | 6253 | 8105 | 4396 | 82692 |
| best of 8 for each image | 8327 | 24071 | 16878 | 6131 | 5428 | 3848 | 64683 |
| our PNG, effort 9 | 6872 | 24665 | 21504 | 7234 | 6330 | 4103 | 70709 |

The first version of this table was wrong for images with 16 bits: it was made with a
program that reads 16-bit RGB as 8-bit, and gave 2955 for `photo16`.

- The best settings for each image save 3.1% in all, and 13% on graphics.
- The RCT makes 16-bit photographs larger: their low bits are noise, which is not shared
  by the colors.
- Three small images with few colors go from 180 to 103 thousand bytes with a palette in
  order of brightness.

## Goals / Non-Goals

**Goals:**
- Files no larger than those of OpenJPEG, and smaller when the settings matter.
- 16-bit images as a first-class case.
- Files that common readers open, not only those that read the whole standard.
- Use of many threads, with the same output as one.

**Non-Goals:**
- Lossy compression: the 9/7 wavelet, truncated passes, quality layers, regions of
  interest.
- High-Throughput JPEG 2000 (Part 15). It is much faster, but gives larger files and
  fewer programs read it. It could be a setting or a format of its own, later.
- Part 2 and JPX, the profiles of cinema and broadcasting, markers for random access.
- Pixel density and color spaces declared by number, besides sRGB and its gray.
- Beating PNG or WebP on graphics: the format has no tool for it.

## Decisions

### Name

The crate, the feature and the module are `jpeg2000`, not `jp2`: JP2 is only the
container, and the payload does not include it.

### Steps

1. **Check** size and metadata. Find the exact reductions and up to 256 colors.
2. **Planes**: one plane of `i32` for each component, with the level shift. Where the RCT
   is a candidate, its three planes are made too.
3. **Wavelet and blocks** of each plane, then the choice of the levels.
4. **Choice** between RCT and direct colors, palette, block sizes and tiles.
5. **Packets**, main header and container.

### Levels chosen without repeating the work

The bands of details of the first levels are the same whatever the number of levels.
Only the small image that is left changes. So the encoder codes the details of every
level once, and for each number of levels only the remaining image: one, a quarter, a
sixteenth of the pixels and so on. Trying all of them costs about 2.3 times one
encoding, instead of 6.

The packets of the details are shared too, so the size of every combination is known
exactly, headers included. The same holds for RCT and direct colors: six planes are coded,
and the sums are compared.

Components are coded separately, so each can have its own number of levels and size of
blocks, written in a COC marker when they differ from the common ones, with a QCC if the
levels differ. The bytes of the markers are part of the comparison. Two limits are for the readers:
- With the RCT the three colors have the same number of levels. The standard allows
  more, but OpenJPEG refuses those files, and many programs use it. The maintainer chose
  compatibility: it costs 0.43% on the real images, 1.8% on graphics.
- Every component declares exactly the exponents it needs. The standard accepts a longer
  list, but `jpeg2000-decoder` does not.

At most 5 levels are tried: more save nothing. An image too small for the levels of the
effort gets as many as its longest side allows.

### Palette

The indices are one component with the fewest bits that hold them, from 1 to 8: the level
shift depends on the depth, so unused bits would cost planes. The wavelet rarely helps
indices, so the candidates are few levels, zero included.

The orders are brightness, first appearance, and the one that keeps neighboring colors of
the image close. They come from WebP, so they moved to a hidden module of the core. They
compete with direct colors on the size of the file, with the `pclr` and `cmap` boxes
counted. A requested palette keeps its order.

### Code blocks

- 64×64 by default, the largest area the format allows. High efforts also try oblong
  blocks of the same area. Smaller ones save almost nothing more.
- Each block is coded in one segment, with the shortest valid ending: the decoder supplies
  ones after the end, so trailing bytes that it would supply by itself are removed.
- The optional modes of the blocks (termination of each pass, reset of the contexts,
  vertical causality, segmentation symbols) only add bytes, and stay off.
- The bypass of the arithmetic coder in the lowest planes stays off. With OpenJPEG, files
  with it are 3.2% larger in 20% less time, 12% larger on graphics. As one more
  candidate it would save 0.14%, and 0.9% on the 16-bit photographs, for twice the work.

The contexts of a block are kept in packed flags, one word for each column of four
samples, so that empty columns are skipped at once.

### Tiles

From effort 2 the encoder also tries a grid of square tiles, each with its own levels, RCT
and blocks in the header of its tile-part. The same grid serves the whole image, as the
format requires. A palette is shared by all the tiles.

This gives much more than expected before the implementation. Total for all the levels
and color forms, in thousands of bytes, when one tile competes with a grid of this side:

| one tile | 1024 | 512 | 256 | 128 | 64 | 256, 128 and 64 |
|---|---|---|---|---|---|---|
| 64475 | 63769 | 63577 | 63253 | 63028 | 63395 | 63003 |

Small tiles do not slow down the readers: OpenJPEG decodes ten images in 2.9 seconds with
one tile and with tiles of 128.

With small tiles the headers matter. The main header declares the settings that make
the sum of the tiles smallest, among the four most common. Then each tile chooses
again, knowing what it costs to differ: nothing, the markers of some components, or
all the markers.

A grid is used only if the file gets smaller. The number of tiles is at most 65535, and a
grid that would have more is not tried. The last tile-part may leave its length open, so a
single tile has no limit of 4 GiB.

### Packets

One layer, one packet for each resolution and component of a tile, no precincts and no
optional markers. Progression LRCP, the default of most encoders. The order does not
change the size.

### Number ranges

Samples of 16 bits take 17 bits after the RCT and a few more after the wavelet: `i32`
is enough. The guard bits start from 2, as in other encoders. The encoder computes the
planes that the blocks really use and, if they are more than declared, starts again with
one more guard bit, instead of trusting a bound.

Lengths of files and boxes are `u64`. The codestream box uses the extended length when it
exceeds 32 bits.

### Container

`jP  `, `ftyp`, `jp2h` (`ihdr`, `colr`, then `pclr`, `cmap` and `cdef` if needed), UUID
boxes, `jp2c`. The metadata comes first, so a reader finds it without skipping the
image. `cdef` is written only with alpha, and declares it as straight and valid for all
the color channels.

JP2 allows only "restricted" profiles: gray, or RGB with a matrix and curves. Other
encoders store any profile under the same label. We refuse the others, recognized by
their `A2B` tags, because the file would not conform. The error says so, and a user
can still take the payload and write another container.

EXIF has no place in the standard. The UUID box is the one ExifTool uses. The
alternative was to refuse EXIF, as `image-input` allows, but that would serve nobody:
readers that do not know a UUID box must ignore it.

### Parallelism

In parallel: conversion, tiles, components, rows and groups of columns in the wavelet, and
above all the code blocks, which take most of the time. Each result depends only on its own
block, and results come in the order of the blocks from `primitives::parallel::map`.

Memory: a plane of `i32` for each component, twice with both color forms, plus the
coded blocks. Tiles of one grid are processed in groups of at most 2^25 pixels.

### Interface

```rust
Jpeg2000Encoder::new()
Jpeg2000Encoder::new().with_palette(palette)
```

Levels, blocks and tiles are not settings: effort and preset choose them. They can be
added later without changing the output of who does not use them.

### Efforts and presets

Everything in a row is combined. Each effort tries all that the one before tries; a test
checks it. Efforts in the same row are equal.

| Effort | Levels | Colors | Blocks | Tiles | Palette |
|---|---|---|---|---|---|
| 0 | 5 | RCT | 64×64 | one | by brightness |
| 1 | 5, 0 | RCT | 64×64 | one | by brightness |
| 2 | 5, 3, 0 | RCT | 64×64 | one, 128 | by brightness |
| 3-4 | 5, 3, 0 | both | 64×64 | one, 128 | by brightness |
| 5-6 | 0 to 5 | both | 64×64 | one, 128 | three orders |
| 7 | 0 to 5 | both | and 32×128, 128×32 | one, 128 | three orders |
| 8 | 0 to 5 | both | = | one, 256, 128 | three orders |
| 9 | 0 to 5 | both | and 16×256, 256×16 | one, 256, 128 | three orders |

Differences of the presets:
- `Photo`: direct colors from effort 1, no palettes up to 4, levels 3 to 5 at efforts 2 to
  4, tiles from 3. Efforts 2 to 4 are faster than in `Generic`.
- `Picture`: effort 1 is like 2 of `Generic`, 2 like 3, and 3 has every level.
- `Graphics`: effort 1 is like 2 of `Generic`; all the orders from 2, every level from 3,
  oblong blocks from 6.

### Measurements

Thousands of bytes on the same images, preset `Generic`, on a processor with 16 threads.
OpenJPEG uses one thread. The times come from a single run.

| | graphics | painting | photo | photo16 | scan | texture | total | seconds |
|---|---|---|---|---|---|---|---|---|
| OpenJPEG, default | 9531 | 24190 | 16937 | 6495 | 5597 | 4029 | 66779 | 9.3 |
| OpenJPEG, best of 8 | 8327 | 24071 | 16878 | 6131 | 5428 | 3848 | 64683 | 80.3 |
| effort 0 | 9528 | 24188 | 16936 | 6495 | 5596 | 3935 | 66678 | 2.1 |
| effort 1 | 8314 | 24188 | 16936 | 6495 | 5375 | 3919 | 65227 | 3.4 |
| effort 2 | 7940 | 23682 | 16935 | 6495 | 5344 | 3888 | 64284 | 5.8 |
| effort 3 | 7802 | 23254 | 16826 | 6125 | 5344 | 3730 | 63081 | 12.1 |
| effort 5 | 7786 | 23239 | 16819 | 6125 | 5322 | 3717 | 63008 | 15.4 |
| effort 7 | 7711 | 23173 | 16812 | 6123 | 5311 | 3703 | 62833 | 47.5 |
| effort 8 | 7710 | 23155 | 16806 | 6123 | 5309 | 3702 | 62807 | 71.1 |
| effort 9 | 7693 | 23151 | 16806 | 6122 | 5300 | 3694 | 62767 | 116.3 |

With one thread, efforts 0, 1, 3 and 5 take 27, 50, 129 and 118 seconds. Times vary between
runs, so effort 5 is not really faster than 3.

Without the images with 16 bits, effort 5 of our encoders, in thousands of bytes:

| | graphics | painting | photo | scan | texture | total |
|---|---|---|---|---|---|---|
| JPEG 2000 | 7786 | 23239 | 16819 | 5322 | 3717 | 56883 |
| WebP | 4354 | 19472 | 16368 | 4827 | 3266 | 48287 |
| PNG | 7048 | 25056 | 21638 | 6434 | 4184 | 64360 |

With 8 bits WebP is smaller on every kind, so JPEG 2000 serves for 16 bits and where
the format is required.

On the generated images, in bytes: OpenJPEG 399748, the best of 8 327635, effort 1 269556,
effort 5 261175, effort 9 260263, our PNG at effort 9 269282.

### Verification

- The conformance kit, with OpenJPEG and `jpeg2000-decoder` as independent decoders.
  The second is not derived from the first, supports Rust 1.88, has no dependencies, and
  gives the samples with their own bit depth. `hayro-jpeg2000` was the alternative: its
  recent versions need Rust 1.92, and the earlier ones give only 8 bits.
- A third, strict decoder in the conformance crate, written from the standard. It tells
  which tools a file uses and checks what the others tolerate: lengths, order of the
  boxes, reserved values, no data after the last packet. Its decoder of blocks also
  serves the tests of the coder.
- ffmpeg, whose decoder is independent too, read correctly 28 real images with palettes
  and with tiles of different settings. This was done once, by hand.
- Edges of the format: sides of 1 to 5 pixels and around the size of blocks and tiles,
  blocks with no planes, noise at 16 bits for the number ranges, bytes 0xFF in the coded
  data and in packet headers, different levels among components.
- The example `compare_jpeg2000`, with OpenJPEG at several settings and our other
  encoders, on the generated and on the real images, the 16-bit ones included.

## Risks / Trade-offs

- [Different levels among components, or tiles with settings of their own, are legal but
  rare, and some readers may fail] → They were tested with OpenJPEG, `jpeg2000-decoder` and
  ffmpeg. The one combination that OpenJPEG refuses is not used. Other readers may
  have limits that we do not know.
- [The text of the standard has subtle rules: endings of the MQ coder, 0xFF bytes, tag
  trees, rounding of odd sizes] → The edges above, and three readers that do not share code.
- [Slow: every bit of every plane goes through the arithmetic coder] → Parallel blocks,
  packed flags, levels without repeated work. Speed comes after compression, and is
  recorded next to the sizes.
- [Few real images have 16 bits or few colors] → The choices on them are the least certain;
  the presets must not depend on a handful of files.
- [Profiles with lookup tables are refused, while other programs write them] → The error
  explains it. Accepting them later would not change any existing file.
- [Two more dev-dependencies, one of which compiles C] → Only in the conformance crate,
  which already does so for PNG and WebP.

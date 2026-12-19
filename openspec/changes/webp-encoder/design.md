## Context

`bit-perfect-core` offers the interface, the palette, the parallel helper, a writer
of bits from the least significant, length-limited Huffman codes and fixed-point
costs. The PNG encoder showed how to organize analysis, candidates and tuning.

VP8L is described in RFC 9649. An image is a single stream of ARGB pixels with 8 bits
per channel. Up to four transforms are applied first; then each pixel is a literal, an
index in a cache of recent colors, or a repetition of earlier pixels. Literals use one
code for green (shared with lengths and cache indices), one each for red, blue and
alpha, and one for distances. The image can be divided into blocks that use
different groups of these five codes.

The decoder cannot skip ahead in this stream, so unlike DEFLATE it cannot be cut into
parts compressed on their own without losing the history and the shared codes.

## Goals / Non-Goals

**Goals:**
- Files at least as small as those of libwebp at comparable levels, and good
  defaults for photographs, paintings, graphics and textures alike.
- Use of many threads, with the same output as one.

**Non-Goals:**
- Lossy WebP, the lossless `ALPH` chunk of lossy files, and changing pixels to save
  space ("near lossless"), even the color of transparent ones.
- Animations. The payload and its layout are enough to build the frames.
- A cleverer stream for readers that do not conform to the RFC.

## Decisions

### Steps

1. **Check** size, depth and metadata, then convert the image to ARGB pixels.
   Find whether it is opaque and gray, and its distinct colors up to 256.
2. **Candidates**: sets of transforms, each with its parameters.
3. **Residuals** of each candidate.
4. **Trial** compression with little work, when the candidates are more than those
   to finish. Images of at most 2^14 pixels skip it, as in PNG.
5. **Final** compression of the best ones: repetitions, cache size, blocks and codes.
6. **Container**.

As in PNG, a candidate is only a description, and the residuals are made when they
are needed and then dropped. Few large images are compressed at once: the candidates
that run together have at most 2^25 pixels in all, or are one at a time. This limits
the memory, not the choices.

### Transforms

| Candidate | For |
|---|---|
| none | repeated pixels, tiny images |
| subtract green | graphics with many colors |
| prediction + subtract green | gray and smooth images, low efforts |
| prediction + color transform | photographs, from the middle efforts |
| palette | at most 256 colors |
| palette + prediction | at most 256 colors in smooth areas |

The parameters are chosen for each block: one of the 14 predictors, or the three
multipliers of the color transform. The choice is the one with the least estimated
size, given what the blocks before have produced. So that blocks can be evaluated in
parallel, "before" means the same group of four rows of blocks. Short groups are
also good for size, because the choice adapts to each area: on three photographs, 1.1%
less than with a single group, and 0.1% less than with 8 rows. The predictors read
the original pixels, which are all known, so the groups do not wait for each other.

The size of the blocks is tried at several values at high effort. The color transform
searches the multipliers from a fixed list, coarse first and then around the best, with
integer costs.

For a palette the encoder tries first appearance, brightness, and an order that keeps
neighboring colors of the image close; a requested palette keeps its order. With at
most 16 entries the format always joins several pixels in one. That depends on the
size of the table, so a requested palette of 17 colors cannot use it even if
the image has two: the requirement to store the palette whole comes first.

### Repetitions

- Lists of earlier positions with the same hash of two pixels, over the whole window of
  the format, 1048456 pixels (2^20 less the 120 codes for nearby positions).
- The lists are built by one thread, since each position needs the one before. Then
  searching is independent for each position, and is done in parallel over fixed
  ranges. Depth limits are counts of candidates.
- The positions just above and to the left are always tried: the format gives short codes
  to the 120 nearest positions in two dimensions, and most matches of images are there.
- Low efforts look one pixel ahead, and take a repetition only if it costs less than
  its pixels, with costs estimated on the whole image. From effort 4 this is only the
  start: a shortest-path search follows, with the costs of the tokens just chosen in
  each area, and is repeated while the result improves.

The shortest path is sequential over the image. It runs on ranges of 2^18
pixels, which may refer to earlier ranges but do not share their last
match. The result does not depend on the threads, and the loss is one match per range.

The matcher of DEFLATE is not reused: it works on bytes, in a window of 32 KiB. The two
share costs and codes, which are in core.

### Color cache

The cache depends only on the pixels, not on how they are coded, so every size from 0 to
11 bits can be evaluated in one pass over the tokens. Low efforts use only a few sizes.
The size is chosen before the shortest path and again after it.

### Codes for areas

Each block of the image starts with its own histograms; similar ones are then joined
while this reduces the estimated size, the cost of describing the codes included.

1. Blocks are first put in a limited number of classes by the entropies of their green,
   red and blue, so that the work does not grow with the square of their number.
2. Each block is assigned again to the class that codes it best, twice.
3. The best pair is joined repeatedly; on a tie, the lowest indices.
4. Each block is assigned again, as in step 2, and the groups left empty are removed.

libwebp picks random pairs here. Ours are in a fixed order, so there is no generator
whose sequence would become part of the format of the output. The smallest blocks,
of 8 pixels, are used if they are not too many for the effort; from effort 5 the next
size is tried too. Many small blocks are one of the most useful settings: on 18 real
images, going from 2600 to 10000 saves 0.9%, and from there to 40000 another 0.7%.

### Codes

`primitives::huffman` gives optimal lengths up to 15 bits. Differences from DEFLATE that
the writer handles:
- a code with one symbol takes no bits at all, and an empty one is written as symbol 0;
- one or two symbols below 256 have a short description;
- the description of the lengths can stop before the end of the alphabet, and repeats
  the last nonzero length.

### Parallelism

In parallel: conversion, candidates, groups of blocks in the transforms, searches,
ranges of the shortest path, histograms of the blocks and sizes of the cache. Writing
the bits is done by one thread. All of it goes through `primitives::parallel::map`, whose
results come in the order of the items.

### Interface

```rust
WebpEncoder::new()
WebpEncoder::new().with_palette(palette)
```

There is no setting for the color type, unlike PNG: a VP8L stream is always ARGB, and
alpha is a hint in its header that conforming decoders do not need. The layout of the
payload is never `Indexed`, since the palette is in the payload.

The alpha hint is set from the pixels, as the RFC recommends, and not from the colors of
a requested palette that the image does not use.

### Metadata

The same errors as PNG. A gray profile is stored if every pixel is gray, and is an error
otherwise, since it cannot describe the colors.

WebP pixels are always RGB, so a gray profile does not match them formally. The RFC does
not forbid it, and libwebp stores any profile unchecked: `cwebp` 1.6.0 writes a gray
one and `webpmux` reads the same bytes back. Refusing it would block gray scans, which
often have one. The cost is that some readers cannot apply it: LittleCMS, through
Pillow, builds no transform from a gray profile to RGB pixels, unless the program makes
them gray first. The documentation of the encoder says so.

Unlike in PNG, a profile never changes the form of the image, because there is only one.

`VP8X` is written only with metadata: simple files are smaller and read by older
programs. The size of the file is checked against the limit, 2^32 - 10 in the RIFF
header.

### What moves to core

Both encoders need access to pixels of any layout and depth, the set of at most 256
distinct colors in order of appearance, and the checks on EXIF, XMP and the header of
ICC profiles. They move to the hidden modules of core. The color spaces allowed
remain a choice of each format. The golden hashes of PNG must not change: they prove
that the move is only a move.

### Verification

- The conformance kit, with libwebp and `image-webp` as independent decoders.
- libwebp is built by `libwebp-sys` from its own sources, in the conformance crate, like
  libpng. If the minimum Rust version excludes a dev-dependency, an earlier version
  of it is used. Decoding asks for exact RGBA output.
- A third decoder in the conformance crate, written from the RFC without code in common
  with the encoder. It is strict, and tells which tools a file uses: transforms, color
  table, size of the cache, groups of codes and repetitions.
- Pixels chosen for the edges of the format: widths around the size of blocks, the last
  pixel of each row, whose top-right neighbor is the first pixel of its own row, matches of 4096
  pixels, distances at the limit of the window, codes with 0, 1 and 2 symbols, more than
  256 groups of codes.
- The example `compare_webp`, with libwebp at levels 0 to 9 and our PNG encoder, on the
  generated images and on the real ones of `docs/tuning-images.md`. The 16-bit
  photographs cannot be stored, so they are listed as left out.

### Efforts and presets

Candidates without a palette. "Smooth" is subtract green and prediction, "colored" adds
the color transform, "mixed" is "colored" without subtracting green, and "separate" is
prediction alone. The numbers are the sides of the blocks of the prediction.

| Effort | Generic | Photo, Picture | Graphics |
|---|---|---|---|
| 0 | smooth 32, with 4 of the 14 modes | = | = |
| 1-2 | smooth 32 | = | none, smooth 32 |
| 3-4 | none, smooth 16, colored 16 | smooth 8, colored 8 | none, green, smooth 16, colored 16 |
| 5-6 | none, green; smooth, colored, mixed 8 | smooth 8; colored and mixed 4 and 8 | = Generic |
| 7 | as 5-6, and separate 8 | as 5-6, and separate 8 | = Generic |
| 8-9 | none, green; the other four with 4, 8 and 16 | = | = |

Up to effort 2, an image that can have a palette always has one. From effort 3 the two
ways compete, and the palette is tried with and without prediction. Its order is the first
appearance (brightness for `Photo` and `Picture`); from effort 3 both, and from effort 5
also the order by neighbors.

| Effort | Nearby | Candidates of the lists | Enough | Caches | Passes | Classes | Blocks | Sizes | Finalists |
|---|---|---|---|---|---|---|---|---|---|
| 0 | 2 | 1 | 32 | 0, 8 | 0 | - | - | - | 1 |
| 1 | 4 | 4 | 32 | 0, 8 | 0 | - | - | - | 1 |
| 2 | 8 | 8 | 64 | 0, 4, 8, 10 | 0 | - | - | - | 1 |
| 3 | 8 | 8 | 64 | 0, 4, 8, 10 | 0 | 3 | 2000 | 1 | 1 |
| 4 | 16 | 16 | 128 | all | 1 | 4 | 5000 | 1 | 1 |
| 5 | 16 | 32 | 256 | all | 2 | 6 | 10000 | 2 | 1 |
| 6 | 32 | 64 | 512 | all | 2 | 6 | 20000 | 2 | 2 |
| 7-8 | 32 | 64 | 512 | all | 3 | 6 | 40000 | 2 | 2 |
| 9 | 120 | 128 | 4096 | all | 4 | 8 | 40000 | 3 | 3 |

"Passes" are the shortest paths, "classes" those for each color channel, "blocks" the most
blocks for the codes. `Photo` and `Picture` finish two candidates from effort 3, and
`Graphics` at 3 and 4. The trial does the work of effort 1.

### Measurements

Thousands of bytes on the real images of `docs/tuning-images.md` without the 16-bit
photographs, preset `Generic`, on a processor with 16 threads. libwebp 1.6 uses one
thread. The rows with seconds come from a single run.

| | graphics | painting | photo | scan | texture | total | seconds |
|---|---|---|---|---|---|---|---|
| libwebp 0 | 9349 | 23613 | 18424 | 5538 | 3934 | 60858 | 1.9 |
| libwebp 1 | 5353 | 20959 | 17134 | 5261 | 3412 | 52120 | 6.7 |
| libwebp 3 | 4761 | 20233 | 16775 | 5102 | 3341 | 50212 | 13.0 |
| libwebp 6 | 4623 | 20161 | 16748 | 5080 | 3339 | 49952 | 18.7 |
| libwebp 9 | 4353 | 19861 | 16481 | 4948 | 3240 | 48883 | 372.7 |
| our PNG 5 | 7048 | 25056 | 21638 | 6434 | 4184 | 64360 | 6.7 |
| our PNG 9 | 6872 | 24665 | 21504 | 6330 | 4103 | 63475 | 61.8 |
| effort 0 | 5384 | 22160 | 18160 | 5390 | 3646 | 54740 | |
| effort 1 | 5294 | 21968 | 18020 | 5346 | 3560 | 54188 | 3.2 |
| effort 2 | 5224 | 21858 | 17959 | 5328 | 3544 | 53912 | |
| effort 3 | 4754 | 20399 | 16880 | 5122 | 3404 | 50559 | 11.4 |
| effort 4 | 4533 | 19894 | 16677 | 4995 | 3342 | 49441 | |
| effort 5 | 4354 | 19472 | 16368 | 4827 | 3266 | 48287 | 25.6 |
| effort 6 | 4348 | 19389 | 16306 | 4798 | 3264 | 48105 | |
| effort 7 | 4306 | 19304 | 16249 | 4795 | 3235 | 47888 | 46.9 |
| effort 8 | 4271 | 19196 | 16213 | 4779 | 3228 | 47687 | |
| effort 9 | 4258 | 19176 | 16200 | 4768 | 3231 | 47634 | 132.2 |

With one thread, efforts 2 and 5 take 8 and 99 seconds: effort 5 does several times the
work of libwebp 6, for files 3.3% smaller.

`Photo` at effort 5 gives photographs 0.4% and paintings 0.6% smaller than `Generic`, in
about 1.6 times the time on this collection. `Graphics` matters at low efforts: on the
21 images of that kind, 0.2% less at efforts 3 and 4.

The order of palettes by neighbors saves 0.2% at effort 9 on the three images that come
from a palette, and takes no measurable time.

On the generated images, in bytes: libwebp 6 127150, libwebp 9 124610, effort 5 123398,
effort 9 122684, our PNG at effort 9 153771.

## Risks / Trade-offs

- [The targets are against libwebp at its highest level, which is the product of years of
  tuning] → every tool it uses is in this design. If a target is missed, the
  change stops and the maintainer decides: the requirement is not lowered quietly.
- [Memory: 4 bytes per pixel for each copy, and as many for the lists of positions; the
  largest image has 2^28 pixels] → candidates are compressed a few at a time, and the
  lists depend only on the residuals of one of them.
- [The shortest path and the choice of predictors are sequential by nature] → fixed
  groups and ranges; their cost in size is measured against a single group.
- [Moving code out of the PNG crate may change its output] → its golden hashes.
- [Slower tests] → the images of the kit are small; the time is checked before closing the
  change.

## Open Questions

- Whether WebP should be in the default features of the facade once there are more formats.

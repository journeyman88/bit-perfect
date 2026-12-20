## Context

A QOI file is a header of 14 bytes, a sequence of chunks aligned to bytes, and an end
marker of 8 bytes. Each chunk gives one pixel, except runs:

| Chunk | Bytes | Meaning |
|---|---|---|
| run | 1 | the previous pixel, 1 to 62 times |
| index | 1 | a color in a table of 64 |
| diff | 1 | red, green and blue each change by -2 to 1 |
| luma | 2 | green changes by -32 to 31, red and blue by -8 to 7 more |
| RGB | 4 | a new color with the same alpha |
| RGBA | 5 | a new color |

The table holds the last color seen for each value of a fixed hash. There are no
entropy codes and no parameters.

`bit-perfect-core` already has the interface, the access to pixels of every layout and the
check for exact 16-bit samples. PNG and WebP define the conventions for layouts, errors and
tests.

## Goals / Non-Goals

**Goals:**
- The smallest valid files, readable by every decoder.
- Speed at least comparable to the reference implementation, since that is why
  the format is chosen.

**Non-Goals:**
- Extensions of the format, or a general compressor on top of it.
- Splitting the image to encode it incrementally: the common interface takes a whole
  image.

## Decisions

### The greedy choice is the best one

What a chunk can refer to is the previous pixel and the table. Both depend only on the
pixels already covered, not on the chunks that covered them (with one exception, below). So
the choice for one pixel does not affect the cost of the next:

- a pixel equal to the previous one extends a run, which adds at most one byte for every
  62 pixels, while any other chunk takes at least one byte for each pixel;
- any other pixel takes the shortest chunk that can give it.

Taking the shortest at each step is therefore optimal, apart from that exception, and this is what the
reference does. There is nothing for effort or presets to improve: they are accepted, as
the common interface requires, and have no effect. Alternatives:

- Returning an error for efforts other than one: it would break code that uses encoders
  without knowing their format.
- Spending effort on changes that are not lossless, such as colors under transparent
  pixels: excluded by the project.

Index and diff both take one byte. The order is that of the reference: index first. The
output is then the same as the reference, which gives a strong test for free.

### The table after an initial run

The decoder starts from opaque black. If the image starts with it, the first chunk is a run.
The reference decoder then puts black in the table; the `qoi` crate (0.4.1) does not,
because it skips the table after a run. The text of the specification does not
settle the case.

The encoder therefore never uses black from the table until another chunk has produced it. The
reference encoder behaves the same way, because it does not update the table in a run.
This is the only case in which a run could have changed the table: in all the others
the color is already there.

A single black pixel at the beginning could also be written as a difference of zero, which
takes one byte like a run and puts black in the table for every decoder. An image where
black comes back would save up to 4 bytes, once. The encoder gives them up: being identical
to the reference is worth more, as a check and for who compares files. The exhaustive
search in the tests found this case.

### Only the position of the hash

The table starts full of transparent black. If another color has taken the position of that
color, its value can still be found at positions not used yet, and an index to one of them would
save a few bytes. The specification says that an encoder writes the position given by the
hash, so this encoder does not use the others, and neither does the reference.

### One pass over the source

The function is generic over the layout and the depth, through `with_pixels`, and reads
the source without converting it first. The pass also finds whether every pixel is opaque, which
the header needs, and stops at the first sample that needs 16 bits. The header is
written last, when the number of channels is known.

Pixels are compared as 32-bit integers made from their bytes in a fixed order, and the hash
is computed in `u32`. Nothing depends on the byte order of the machine.

The output buffer grows as needed. Reserving the worst case, 5 bytes per pixel, would
take more memory than the source for almost every image.

### Many threads

Whether to use them was left to the measurements, with the criterion of halving the time on
large images. They give more than four times the speed with 16 threads, so they are used, with
`single_thread` false, from four parts of 65536 pixels; below that, one pass is faster.

1. In parallel, each part is read backwards to find how it changes the state: the last color
   at each position of the table, the last pixel, and how many pixels at the end are equal.
   It stops when all the 64 positions are known.
2. In order, the state before each part follows from those changes.
3. In parallel, each part is encoded from its state. The run at its end is not written: the
   next part continues it.

Every part starts with the state it would have in a single pass, so the bytes are the same for
any division.

### Measurements

67 real images of `docs/tuning-images.md`, 81 megapixels, as RGB or RGBA; the best of five runs for
each image, on a processor with 16 threads.

| | Bytes | Millions of pixels per second |
|---|---|---|
| default, 16 threads | 81073900 | 1399 |
| one thread | 81073900 | 315 |
| `qoi.h` | 81073900 | 255 |
| `qoi` crate 0.4.1 | 81073900 | 329 |
| our PNG, effort 0 | 67495234 | 120 |
| our WebP, effort 0 | 54740220 | 36 |

On the small generated images, all below the threshold: 676 with one thread, 422 for
`qoi.h`, 743 for the `qoi` crate.

### Payload

Only the chunks. The end marker is a constant, carries no information about the image, and
belongs to the container like the header. The bytes around the payload can be rebuilt from
the layout, except the color space, which is a setting of the caller.

### Declared channels

3 or 4 depending on the pixels, not on the layout of the source, as for WebP. The byte is only
informative and does not change the chunks. Readers that use it to choose the output format
avoid a useless alpha channel.

### Color space

```rust
QoiEncoder::new()
QoiEncoder::new().with_color_space(ColorSpace::Linear)
```

`ColorSpace` has two values, `Srgb` and `Linear`, and belongs to this crate: the PNG type of
the same name describes other things. The bytes 0 and 1 are the only ones allowed.

### Limits

The header holds 32 bits for each side and the specification sets no other limit, so the
encoder sets none. The reference implementation and the `qoi` crate refuse images of about
400 million pixels or more. The documentation of the encoder says so; an error would stop users
whose readers have no such limit.

### Metadata

Any metadata is an error, also an sRGB profile that the color space byte would describe:
`image-input` forbids dropping metadata silently, and telling which profiles are
equivalent to sRGB is not a task for an encoder.

### Verification

- The conformance kit with two decoders: the reference implementation and the `qoi` crate.
- `qoi.h`, the reference, is copied into `bit-perfect-conformance` with its MIT license and the
  commit it comes from, and built by its `build.rs`. Copying one header is simpler than
  depending on a binding crate.
- A small reader of chunks, written from the specification, that checks the rules: no index to
  an entry not yet produced, no two equal indices in a row, nothing after the end marker.
- Chunks identical to those of the reference on every image of the kit.
- An exhaustive search of the shortest sequence of chunks on small images, with the bound of
  4 bytes when they start with black.
- Values at the edges of each chunk: differences at their limits and just beyond, also when they
  wrap around 255; runs of 1, 61, 62, 63, 124 and 125 pixels, at the end of the image too; colors with
  the same hash.
- The example `compare_qoi`: size and speed against the reference, the `qoi` crate and the
  other encoders at effort 0, on generated and real images.

## Risks / Trade-offs

- [Options without effect may surprise users] → the documentation of the encoder says it,
  and points to PNG and WebP for smaller files.
- [Golden hashes repeat the same value for each effort and preset] → no change to the kit:
  the repetition proves the requirement.
- [Speed has no automatic test, because times vary] → it is measured with the example and
  recorded here.

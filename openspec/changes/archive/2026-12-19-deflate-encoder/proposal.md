## Why

PNG stores its pixels as a zlib stream, so a PNG encoder needs a DEFLATE encoder
first. Writing one for this project is the only way to guarantee its output and
to control how it splits work between threads.

## What Changes

- A new internal module of `bit-perfect-core`, `deflate`, that
  compresses bytes to raw DEFLATE
  (RFC 1951) or zlib (RFC 1950) at efforts 0 to 9.
- It works in parallel on large inputs, with output that does not depend on the
  number of threads.
- The primitives that VP8L will also need go to `bit-perfect-core`, for the use
  of the codecs only: a bit writer, length-limited Huffman codes, fixed-point
  bit costs, and a helper for parallel work.
- A comparison tool for size and speed against established libraries.

Decompression, gzip and streaming are not included. The compressor is
for the encoders of the project and is not part of the public API.

## Capabilities

### New Capabilities

- `deflate`: what the compressor accepts and produces, its options, its limits
  on work and expansion, and its compression targets.

### Modified Capabilities

None. The general rules in `bit-exactness` apply as they are.

## Impact

- New internal modules in `bit-perfect-core`.
- First runtime dependency: `rayon`, used only by `bit-perfect-core`.
- New dev-dependencies: `miniz_oxide`, `libdeflater` and `flate2` with zlib. The last
  two compile C code, so running the tests needs a C compiler; using the library
  does not.

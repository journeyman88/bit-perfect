## Context

The workspace has the common interface and the conformance kit, but no
compression code. This is the first code to which the rules of `bit-exactness`
really apply: heuristics, cost estimates and parallel work.

PNG is the main user. Its data are filtered rows, up to several gigabytes, and
its encoder will want to compress several candidates at once.

## Goals / Non-Goals

**Goals:**
- Output identical everywhere, with useful parallelism even on a single image.
- High effort close in size to the best compressors (libdeflate 12, Zopfli).
  This is an aim to measure, not a requirement.
- Primitives that VP8L can use without changes.

**Non-Goals:**
- Decompression, gzip, streaming, preset dictionaries.
- SIMD. The code is organized so that it can be added later without changing the
  output.
- Finding the PNG filters, which belongs to the PNG change.

## Decisions

### What goes in `bit-perfect-core`

| Primitive | Where | Reason |
|---|---|---|
| Bit writer (least significant bit first) | core | same order in DEFLATE and VP8L |
| Length-limited Huffman codes | core | canonical, at most 15 bits, in both |
| Fixed-point logarithm and bit costs | core | same calculation |
| Helper for parallel work | core | one place for the threading rules |
| DEFLATE compressor, with its match finder | core, in the module `deflate`, beside `primitives` | not tied to one image format: TIFF uses it too |
| PNG filters, VP8L transforms | their codecs | specific to the format |

Code belongs to core when it is not tied to one image format. `primitives` holds
the elementary parts; `deflate` is a complete compressor built on them, and they
never depend on it.

A separate crate for DEFLATE was written first and then merged into core. It
gave no more modularity than a module, and added a crate to publish and a public
API to maintain. Its one advantage, use outside this project, is not a goal. If
it becomes one, the module depends only on the other primitives and can be
extracted without changing the output.

The match finder stays private to the DEFLATE module: it works on bytes, while
VP8L needs pixels and a larger window. VP8L will show which part, if any, is
really common.

Other crates must be able to call both modules, so they are public but
`#[doc(hidden)]`, documented as not being part of the API. This is safe
because the crates require each other at the exact same version.

### API

```rust
pub fn deflate(data: &[u8], options: &DeflateOptions) -> Vec<u8>;
pub fn zlib(data: &[u8], options: &DeflateOptions) -> Vec<u8>;
```

`DeflateOptions` has `effort` and `single_thread`. There is no preset: presets
describe images, and the bytes seen here are already filtered. The zlib header
is always `78 9C`, whatever the effort, because decoders ignore the level.

### Segments

The input is split into segments whose length depends only on the effort, and
each is compressed independently. `single_thread` uses the same segments.

Unlike separate streams, a segment may refer to the 32 KiB of input before it:
the whole input is in memory, so its search starts by indexing those bytes. The
only losses are matches that would cross the boundary and separate statistics.
Segments are long enough to make this negligible (see Measurements).

Alternatives considered: no split, which leaves a large image on one core at the
efforts where it matters most; a split by number of threads, which the contract
forbids.

### Joining segments

Segments end at any bit, and are joined by shifting bits, without the padding of
a sync flush. Stored blocks are the complication: they start at a byte boundary,
so their length depends on what comes before. A compressed segment is therefore a
list of pieces, either bits or a range of input to store, and the sequential
join writes the headers and the padding of stored blocks.

The choice between stored and compressed must not depend on the final position
either, so it assumes the largest padding, 7 bits.

### Efforts

| Effort | Parsing | Candidates | Stop length | Passes × rounds | Smallest block (tokens) |
|---|---|---|---|---|---|
| 0 | greedy | 1 | 32 | | 16384 |
| 1 | greedy | 4 | 32 | | 8192 |
| 2 | lazy | 6 | 32 | | 8192 |
| 3 | lazy | 12 | 48 | | 8192 |
| 4 | lazy | 24 | 96 | | 4096 |
| 5 | lazy | 48 | 130 | | 4096 |
| 6 | lazy | 128 | 258 | | 4096 |
| 7 | minimum cost | 24 | 130 | 1 × 1 | 2048 |
| 8 | minimum cost | 64 | 258 | 3 × 2 | 1024 |
| 9 | minimum cost | 200 | 258 | 6 × 3 | 1024 |

Efforts 0 to 6 search hash chains; 7 to 9 search binary trees, which give a match
of every useful length. The constants are in `level.rs` and are fixed by the
golden hashes.

Blocks start from short parts, and neighbors are joined while the estimated size
decreases: in order up to effort 6, the best pair first from 7. From effort 7 the
division is repeated after each round of parsing.

Minimum-cost parsing finds the cheapest path through literals and matches given
the cost of each symbol, then takes new costs from the result and repeats. The
best pass is kept, not the last, since costs may oscillate; on a tie, the first.

Every block is written in the cheapest of the three forms, stored, fixed or
dynamic, compared by exact length. On a tie the order is stored, fixed, dynamic.

### Limited work

Hash chains become quadratic on repetitive input without limits. Candidates per
position are limited, and a match of the stopping length ends the search and
skips the positions it covers. The number of passes is constant. The search
counts its steps in test builds, so the limit is tested by counting and not by
measuring time. Minimum-cost parsing tries at most 256 lengths per position in
each pass.

### Huffman codes

Package-merge gives optimal lengths within the limit (15 bits, or 7 for the code
length code). Heuristics that repair the lengths of an ordinary Huffman tree are
faster but not optimal. Symbols are ordered by frequency and then by value, which
leaves no ties.

Some decoders reject an incomplete code, even where RFC 1951 allows it. A code
with fewer than two symbols gets unused ones until it has two, at a cost of a few
bits.

### Costs

Costs are `u32` with a fixed number of fractional bits, and totals are `u64`. The
logarithm comes from the position of the highest bit and a table built at compile
time with integer arithmetic. The exact values are a convention: what matters is
that they are the same everywhere.

### `rayon` for parallel work

A helper in core applies a function to every item of a list and returns the
results in order, on the calling thread if `single_thread` is set. It is the only
code that touches threads, so the rule on the calling thread is tested once, on
it and through the compressor.

`rayon` is pure Rust and cannot affect the output, because results are collected
by index; it therefore needs no exact version. Compared with
`std::thread::scope`, it shares one pool with the caller: pixel-perfect already
uses `rayon` to encode many images, and threads created here would compete with
those. It also handles nested parallelism, such as PNG candidates that each
compress in segments, and lets the user limit the threads with their own pool.

### Verification

- Round trips with three decompressors: `miniz_oxide`, `libdeflater` and zlib
  (`flate2` with `libz-sys`, built from its own sources).
- Golden hashes, with the functions of `bit-perfect-conformance`.
- Test data generated with integers: empty, one byte, lengths around every limit
  (258, 32768, 65535, segment length), runs, periods, text, filtered rows of the
  kit images, random bytes, and hostile input for the search.
- Huffman lengths compared with an exhaustive search on small alphabets.

The comparison tool is the example `compare_deflate` of `bit-perfect-core`. It
prints size and time for every effort and for the reference libraries. Times are
only printed, never tested.

## Measurements

Benchmark data of the repository, 4.86 MB, one thread of the development machine.
Speeds are only indicative.

| Compressor | Total bytes | MB/s |
|---|---|---|
| zlib 6 | 1087240 | 78 |
| zlib 9 | 1075632 | 22 |
| libdeflate 6 | 1037576 | 211 |
| libdeflate 12 | 991567 | 10 |
| effort 0 | 1088491 | 181 |
| effort 1 | 1066518 | 152 |
| effort 5 | 1032950 | 105 |
| effort 6 | 1024445 | 80 |
| effort 7 | 999569 | 8.3 |
| effort 8 | 990902 | 3.4 |
| effort 9 | 990457 | 2.0 |

On 16 MB of text with 16 hardware threads, parallel work was from 7 to 9 times
faster than `single_thread`.

What the measurements decided:
- **Segments of 128 KiB (efforts 0-6) and 256 KiB (7-9).** Doubling them made the
  total only 0.02-0.05% smaller and halves the parallel work available.
- **All lengths are tried in minimum-cost parsing.** Trying only the longest of
  each length symbol made screenshots 2-3% larger and was not much faster.
- **The shortest useful match depends on how many different bytes are common.** It
  made noisy photographic rows 5% smaller at efforts 0 to 6.

Between efforts 6 and 7 speed drops about ten times. Most of the time of the high
efforts goes into the passes over the matches.

## Risks / Trade-offs

- [The compression targets may fail on some kind of data] → they apply to the
  total of fixed data, and the tool shows each file.
- [`rayon` brings a few more crates to users] → all are widely used; if the
  dependency becomes a problem, only the helper changes.
- [Minimum-cost parsing uses several times the input in memory] → it works on one
  segment at a time, so memory depends on the segments in progress.
- [Later tuning changes the output] → allowed in minor releases before 1.0, and
  the golden hashes make it visible.
- [Test libraries in C make the tests harder to build on some targets] → the CI
  jobs already have the needed C compilers; this must be confirmed on GitHub.

## Open Questions

- Whether the PNG encoder needs a quick estimate of the compressed size to choose
  filters. It is left to the PNG change.

# Contributing

## How changes are made

A change to behavior starts as an OpenSpec proposal, not as a code patch. Each
change in [`openspec/changes/`](openspec/changes/) has a proposal, a design,
delta specs and tasks. Once implemented it is archived, and its deltas are
merged into [`openspec/specs/`](openspec/specs/), the source of truth for what
the library does.

Specs, documentation and code comments are in English.

## Layout

- `crates/bit-perfect/`: the crate users depend on.
- `crates/bit-perfect-core/`: common types, and the internal primitives that are
  not tied to one image format, such as Huffman codes and DEFLATE.
- `crates/bit-perfect-jpeg2000/`: the lossless JPEG 2000 encoder.
- `crates/bit-perfect-png/`: the PNG encoder.
- `crates/bit-perfect-qoi/`: the QOI encoder.
- `crates/bit-perfect-webp/`: the lossless WebP encoder.
- `crates/bit-perfect-conformance/`: checks and test tools, never published.

## Keeping the output identical everywhere

Clippy and the tests reject floating point, `isize`, narrowing `as` casts,
integer literals of implicit type, native byte order, hash maps, clocks and the
number of cores. Some mistakes have no automatic check, so look for them in
review:

- **Arithmetic in `usize`.** Its width depends on the platform. Compute in `u32`
  or `u64`, and convert to `usize` only to index.
- **Unstable sorts.** The order of elements that compare equal may change with
  the Rust version. Use a stable sort, or a key that makes every element
  distinct.
- **Overflow.** Plain operators panic in debug builds and wrap in release
  builds. Where overflow is possible, use `wrapping_*`, `checked_*` or
  `saturating_*`.
- **Ties.** Among candidates of equal cost, the one with the lowest index wins,
  whichever finishes first.

The floating-point check covers everything in `src/`. Tests that need floating
point go in `tests/`, with an `#![allow(...)]` for the lints.

## Testing an encoder

Every encoder runs the kit of `bit-perfect-conformance` (`kit::assert_conforms`)
in its tests. It checks that the output is lossless, does not depend on threads
and matches the golden hashes.

When an output change is intended, rewrite the hashes and record the change in
the changelog:

```sh
UPDATE_GOLDEN=1 cargo test --workspace
```

To see how a change affects the size and speed of DEFLATE, compared with zlib
and libdeflate:

```sh
cargo run --release -p bit-perfect-core --example compare_deflate
```

The same for PNG, compared with libpng, the `png` crate and oxipng. The benchmark images
are generated; give it real PNG files too, because what works on one kind of
image may not work on another. [`docs/tuning-images.md`](docs/tuning-images.md)
lists those used so far:

```sh
cargo run --release -p bit-perfect-png --example compare_png
cargo run --release -p bit-perfect-png --example compare_png -- -p photo test-imgs
```

And for WebP, compared with libwebp and with our PNG encoder. At its highest level
libwebp takes minutes on many images; `-o` leaves out the other encoders:

```sh
cargo run --release -p bit-perfect-webp --example compare_webp
cargo run --release -p bit-perfect-webp --example compare_webp -- -o -e 159 test-imgs
```

And for JPEG 2000, compared with OpenJPEG and with our other encoders:

```sh
cargo run --release -p bit-perfect-jpeg2000 --example compare_jpeg2000
cargo run --release -p bit-perfect-jpeg2000 --example compare_jpeg2000 -- -o -e 159 test-imgs
```

For QOI only the speed can change, because the files must be those of the reference
implementation:

```sh
cargo run --release -p bit-perfect-qoi --example compare_qoi -- test-imgs
```

These four accept the same options: `-v` checks our files with the reference decoder,
`-d` adds images made from the others (gray, with a palette, with 12 bits), and `-t FILE`
writes the size and time of each image as a table. The documentation of
`bit_perfect_conformance::compare` lists them all. For the times with one thread, set
`RAYON_NUM_THREADS=1`.

The tables of the README and of `docs/performance_*.md` come from those measurements. To
write them again, measure everything on an idle computer, one command at a time, first with
all the threads and then with `RAYON_NUM_THREADS=1`:

```sh
cargo run --release -p bit-perfect-png --example compare_png -- -d -t png.tsv test-imgs
cargo run --release -p bit-perfect-webp --example compare_webp -- -d -t webp.tsv test-imgs
cargo run --release -p bit-perfect-qoi --example compare_qoi -- -d -t qoi.tsv test-imgs
cargo run --release -p bit-perfect-jpeg2000 --example compare_jpeg2000 -- -d -t jpeg2000.tsv test-imgs
```

The encoders that use only one thread need only the second. `-n` chooses encoders by name,
and `-r 3` makes the times of the fast ones steadier. Of several measurements of the same
encoder, the tables take the shortest time of each image, so measure all the encoders the
same number of times. The tables of the presets also need `-o -p PRESET`, with one
thread, at the effort that they show. Then:

```sh
cargo run -p bit-perfect-conformance --example performance_tables -- README.md docs/performance_*.md *.tsv
```

## Checks

The tests need a C compiler, for the libraries they compare with. The published
crates do not.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p bit-perfect --no-default-features --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --release --locked
cargo test -p bit-perfect-conformance --test lints --locked -- --ignored
```

[`.github/workflows/checks.yml`](.github/workflows/checks.yml) also runs the
tests with the minimum Rust version, on macOS and Windows, and on a 32-bit and a
big-endian target.

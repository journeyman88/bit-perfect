## Why

JPEG 2000 is the format of many archives, libraries, medical and geographic systems,
and of images inside PDF files. It also improves where our other formats are weakest:
16-bit photographs. On the four of our tuning set, the best settings of the reference
encoder take 6.13 MB without loss, against 7.23 MB for our PNG encoder at its highest
effort, and WebP cannot store them.

## What Changes

- A new crate, `bit-perfect-jpeg2000`, with `Jpeg2000Encoder`, which implements
  `ImageEncoder` for the reversible path of JPEG 2000 Part 1.
- The complete file is a JP2 file. The payload is the codestream, which other
  containers such as PDF store as it is, and which is also a valid `.j2k` file.
- Every channel layout is accepted, with 8 and 16 bits per sample, stored as they are.
- The encoder looks for the settings that suit each image: number of wavelet levels for
  each component, color transform, palette, size of the code blocks, and tiles with
  settings of their own. Effort and preset decide how much it looks for.
- A setting to impose a palette, as for the other formats.
- ICC profiles, EXIF and XMP.
- The facade gets the feature `jpeg2000`, enabled by default.

Not included: lossy compression, High-Throughput JPEG 2000 (Part 15), the extensions of
Part 2, several quality layers, the profiles of digital cinema and broadcasting, pixel
density, and decoding.

## Capabilities

### New Capabilities

- `jpeg2000`: the files and payloads the JPEG 2000 encoder writes, its limits, exact
  reductions, palettes, metadata and compression targets.

### Modified Capabilities

None. The encoder meets `encoder-interface`, `image-input`, `encoding-options` and
`conformance-kit` as they are.

## Impact

- New crate `bit-perfect-jpeg2000`; `bit-perfect` gets the feature `jpeg2000`.
- Public API of `bit-perfect-core`: no change. The orders of palettes move there from the
  WebP encoder, in a hidden module; the output of WebP does not change.
- Runtime dependencies: none besides `bit-perfect-core`.
- New dependencies of the conformance crate, which is not published: OpenJPEG, a
  reference implementation of the standard, built from its own sources by
  `openjpeg-sys`; and `jpeg2000-decoder`, an independent decoder in Rust.
- The build with each format alone, in CI, gets one more case.

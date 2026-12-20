## Why

QOI trades size for speed and simplicity: files are larger than PNG or WebP, but
encoding and decoding take a single pass with a few operations per pixel. It suits
caches, intermediate files, game assets and programs that need a tiny decoder, uses
that the other two encoders do not cover well.

## What Changes

- A new crate, `bit-perfect-qoi`, with `QoiEncoder`, which implements `ImageEncoder`.
- Every channel layout is accepted. QOI stores 8 bits per sample: 16-bit images are
  accepted when the reduction is exact, and are an error otherwise.
- Files are the same bytes that the reference implementation writes, which leave nothing
  to gain by more work, so every effort and preset gives the same result.
- A setting for the color space byte of the header: sRGB, the default, or linear.
- Metadata is an error, because the format has no place for it.
- The facade gets the feature `qoi`, enabled by default.

Extensions of the format, files with several images and decoding are not included.

## Capabilities

### New Capabilities

- `qoi`: the files and payloads the QOI encoder writes, their size, the limits of the
  format and the color space setting.

### Modified Capabilities

None. The encoder meets `encoder-interface`, `image-input`, `encoding-options` and
`conformance-kit` as they are.

## Impact

- New crate `bit-perfect-qoi`; `bit-perfect` gets the feature `qoi`.
- `bit-perfect-core`: no change. Access to the source pixels is already there.
- Runtime dependencies: none besides `bit-perfect-core`.
- To check files and compare speed: the `qoi` crate as a dev-dependency, and the
  reference implementation in C, a single MIT header copied into the conformance crate,
  which is never published.

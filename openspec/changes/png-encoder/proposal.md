## Why

PNG is the most widely supported lossless image format, and the first that makes
this library usable. The interface, the conformance kit and the DEFLATE compressor
are ready.

## What Changes

- A new crate, `bit-perfect-png`, with `PngEncoder`, which implements
  `ImageEncoder` for every channel layout and bit depth.
- Automatic reduction to the smallest exact form: 8 bits, gray, no alpha, a
  transparent color, a palette, or fewer bits per pixel.
- Row filters chosen according to effort and preset, with candidates tried in
  parallel.
- A setting to impose the color type: a given palette, or a fixed type such as
  8-bit RGBA. It serves whoever needs a predictable form: programs that read only
  some color types, containers that embed the payload, such as PDF, and the frames
  of an APNG.
- ICC profiles, EXIF and XMP.
- Settings for the pixel density (`pHYs`), which scans and print need, and for the
  color space without a profile (`sRGB`, `cICP`), which the web and HDR need.
- The facade gets its first encoder, behind the feature `png`, enabled by
  default.

Writing APNG files, interlacing and decoding are not included. Animations need a
common interface, for WebP too, and a change of their own.

## Capabilities

### New Capabilities

- `png`: the files and payloads the PNG encoder writes, its reductions, the
  imposed color type, metadata and compression targets.

### Modified Capabilities

None. The encoder meets `encoder-interface`, `image-input`, `encoding-options`
and `conformance-kit` as they are.

## Impact

- New crate `bit-perfect-png`; `bit-perfect` gets the feature `png`.
- `bit-perfect-core`: a new variant of `EncodeError`, for an image that the
  imposed color type cannot store; DEFLATE finds more matches of three bytes
  and drops those that cost more than their literals, so its output and its
  golden hashes change.
- Runtime dependencies: none besides `bit-perfect-core`.
- New dev-dependencies, to check files and compare sizes: `png` and `oxipng`; libpng, the reference implementation, in the conformance crate, which
  builds it from its own sources.

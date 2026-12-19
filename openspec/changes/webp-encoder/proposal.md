## Why

Lossless WebP usually gives smaller files than PNG for images with 8 bits per
sample, and browsers and most image programs read it. The interface, the
conformance kit and the primitives are ready, and a second format shows whether
the common interface really is common.

## What Changes

- A new crate, `bit-perfect-webp`, with `WebpEncoder`, which implements
  `ImageEncoder` for lossless WebP (VP8L).
- Every channel layout is accepted. WebP stores 8 bits per sample: 16-bit images
  are accepted when the reduction is exact, and are an error otherwise.
- All the tools of the format: prediction, color transform, palettes with several
  pixels in one, color cache, repetitions, and different codes for different areas
  of the image. Effort and preset decide how much to look for the best use of them.
- A setting to impose a palette, as for PNG.
- ICC profiles, EXIF and XMP, in the extended file format.
- The facade gets the feature `webp`, enabled by default.

Lossy WebP, modes that alter pixels to save space, animations and decoding are not
included. Animations need a common interface, for PNG too, and a change of their
own.

## Capabilities

### New Capabilities

- `webp`: the files and payloads the WebP encoder writes, its limits, palettes,
  metadata and compression targets.

### Modified Capabilities

None. The encoder meets `encoder-interface`, `image-input`, `encoding-options` and
`conformance-kit` as they are.

## Impact

- New crate `bit-perfect-webp`; `bit-perfect` gets the feature `webp`.
- `bit-perfect-core`: access to the source pixels, the set of distinct colors and
  the checks on metadata move there from `bit-perfect-png`, because both encoders
  need them. They stay out of the public API. The output of PNG does not change.
- Runtime dependencies: none besides `bit-perfect-core`.
- New dev-dependencies, to check files and compare sizes: `image-webp`, and
  libwebp, the reference implementation, built from its own sources in the
  conformance crate.

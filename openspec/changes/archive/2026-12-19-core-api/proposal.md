## Why

PNG and WebP must be usable through one interface, and adding a format must not
change the code that uses the others. Defining the interface and its tests
before the encoders keeps the habits of the first format out of it.

## What Changes

- A common trait, `ImageEncoder`, implemented by every format, with two
  encoding functions: one returns the complete file, the other only the
  compressed payload with the description needed to decode it.
- A source image type with 8 or 16 bits per sample in four channel layouts.
- Optional metadata: ICC profile, EXIF and XMP.
- Common options, valid for every format: `effort` (0-9), `preset` and
  `single_thread`.
- A rule for settings that only some formats have: they are part of the encoder
  value, so the common interface does not change.
- A shared palette type, for the encoders that let the user ask for an indexed
  image with given colors.
- One error type for all formats.
- A conformance kit that every encoder must pass.

No real encoder: PNG and WebP follow with their own changes.

## Capabilities

### New Capabilities

- `encoder-interface`: the trait, its two outputs, format information and
  errors.
- `image-input`: the source image, the meaning of lossless, and metadata.
- `encoding-options`: effort, preset, threading, and settings that only some
  formats have, such as a palette.
- `conformance-kit`: the checks every encoder must pass.

### Modified Capabilities

None.

## Impact

- `bit-perfect-core` gets its public API; `bit-perfect` re-exports it.
- `bit-perfect-conformance` gets the kit.
- Depends on `determinism-contract`, which creates the workspace.
- Runtime dependencies: none.

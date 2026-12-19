## 1. Types in `bit-perfect-core`

- [x] 1.1 Implement `ImageView`, `Samples` and the channel layout, with validation and `InputError`
- [x] 1.2 Test: valid images in every layout and depth, zero width or height, wrong number of samples, number of samples that overflows
- [x] 1.3 Implement `Effort`, `Preset` and `EncodeOptions` with the defaults and the `with_*` methods
- [x] 1.4 Test: effort 0 and 9 accepted, 10 rejected; default values
- [x] 1.5 Implement `Palette`, with a shared function that maps an image to indices or returns the first color that is missing
- [x] 1.6 Test: palettes of 0, 1, 256 and 257 colors; repeated colors give the lowest index; gray and 16-bit images; missing color, including one that differs only under full transparency
- [x] 1.7 Implement `Metadata`, `FormatInfo`, `EncodedPayload`, `PayloadLayout`, `PayloadColor` and `EncodeError`
- [x] 1.8 Test: the message of every error gives the values the specs ask for

## 2. Interface

- [x] 2.1 Define `ImageEncoder` and document the guarantees of both functions, including the ICC exception and the handling of metadata
- [x] 2.2 Re-export the public API from `bit-perfect`
- [x] 2.3 Test: different encoders, one of them with settings of its own, used through `Box<dyn ImageEncoder>` and shared between threads

## 3. Conformance kit

- [x] 3.1 Write the integer-only image generator with the coverage the spec asks for
- [x] 3.2 Test: the hashes of the generated samples match recorded values
- [x] 3.3 Implement the checks on repetition, concurrency, threading, decoding and payload, and on the palette for encoders that accept one
- [x] 3.4 Implement golden hashes, with the update through `UPDATE_GOLDEN=1`
- [x] 3.5 Write the raw encoder for tests, with a palette setting, and verify that it passes every check
- [x] 3.6 Test: variants of it that depend on threading, alter transparent pixels, return a different payload, give a wrong layout or reorder the palette are each detected, and the message names the case
- [x] 3.7 Test: a missing or different golden hash fails without writing the file

## 4. Final checks

- [x] 4.1 Document the public API with an example that compiles; `cargo doc` has no warnings
- [x] 4.2 Formatting, Clippy, the source checks, and the tests in debug and release all pass

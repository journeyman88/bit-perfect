## 1. Test tools

- [x] 1.1 Copy `qoi.h` into the conformance crate with its license and origin, build it, and wrap its encoder and decoder; check the build with the minimum Rust version
- [x] 1.2 Write a strict reader of chunks from the specification, which lists them and checks the header, the end marker and the rules on indices
- [x] 1.3 Test: the reference decodes the 8-bit images of the kit that it encodes, and the reader accepts its files and refuses wrong ones

## 2. Encoder

- [x] 2.1 Create `bit-perfect-qoi` with the workspace version, lints and dev-dependencies
- [x] 2.2 Implement the chunks in one pass over the source, with the checks for opaque pixels and 16-bit samples
- [x] 2.3 Test: differences at the limits of each chunk and across 255, changes of alpha, runs around 62 and at the end of the image, colors with the same hash
- [x] 2.4 Define `QoiEncoder` with the color space setting, the header and the end marker, the error for metadata, and implement `ImageEncoder`; document that effort and presets have no effect, and the limit of common readers
- [x] 2.5 Test: header and layout for gray, opaque and transparent images, color space, exact and inexact 16-bit samples, every kind of metadata, same bytes for every effort and preset

## 3. Conformance

- [x] 3.1 Run the conformance kit with the reference and the `qoi` crate as decoders
- [x] 3.2 Test: chunks identical to those of the reference on every image of the kit
- [x] 3.3 Test: images that start with black read by both decoders, and the rules on indices checked by the reader
- [x] 3.4 Test: the size equals the minimum found by exhaustive search on small images
- [x] 3.5 Record the golden hashes

## 4. Speed

- [x] 4.1 Write the example `compare_qoi`, which also accepts PNG files
- [x] 4.2 Measure on generated and real images, improve the pass where it is slower than the reference, and record the results in the design
- [x] 4.3 Decide on many threads with the criterion of the design; if they are added, test that the output is the same with parts of every size and with runs across their borders

## 5. Facade and final checks

- [x] 5.1 Add the feature `qoi` to `bit-perfect`, enabled by default, with an example that compiles; check in CI the build with this format alone
- [x] 5.2 Add the encoder to the facade test that uses every format as `Box<dyn ImageEncoder>`
- [x] 5.3 Update `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md` and the list of formats in `openspec/config.yaml`
- [x] 5.4 Formatting, Clippy, source checks, documentation, and tests in debug, release and with the minimum Rust version all pass

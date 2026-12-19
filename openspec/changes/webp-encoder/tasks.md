## 1. Shared code and test tools

- [x] 1.1 Move the access to pixels, the set of colors and the checks on metadata from `bit-perfect-png` to hidden modules of core, with their tests; the golden hashes of PNG do not change
- [x] 1.2 Add libwebp to the conformance crate: exact decoding, lossless encoding at levels 0 to 9, reading of metadata; check the build with the minimum Rust version
- [x] 1.3 Test: libwebp gives back the images of the kit that it encodes, color under transparent pixels included

## 2. Crate, stream and container

- [x] 2.1 Create `bit-perfect-webp` with the workspace version, lints and dev-dependencies
- [x] 2.2 Write the prefix codes: short and normal descriptions, codes with 0 and 1 symbols
- [x] 2.3 Write the stream without transforms, with literals only, and the simple file format
- [x] 2.4 Test: round trip of the first files with both decoders, codes of 0, 1, 2 and many symbols, a parser of the stream for the other tests

## 3. Transforms

- [x] 3.1 Implement subtract green, prediction with its 14 modes, and the color transform
- [x] 3.2 Implement the choice of their parameters for each block, in fixed groups
- [x] 3.3 Implement the color table, the joining of pixels and the orders of the palette
- [x] 3.4 Test: every transform undone by an implementation of the RFC, with sizes around those of the blocks; 1, 2, 3, 4, 5, 16, 17 and 256 colors; same choices whatever the threads

## 4. Repetitions and color cache

- [x] 4.1 Implement the search of repetitions and the codes of distances, with the 120 nearby positions
- [x] 4.2 Implement the parsers: one pixel ahead, shortest path
- [x] 4.3 Implement the color cache and the choice of its size
- [x] 4.4 Test: longest matches and distances, overlapping matches, all the nearby codes, every size of the cache, limited work on hostile images

## 5. Codes for areas

- [x] 5.1 Implement the histograms of the blocks, their joining and the final assignment
- [x] 5.2 Test: an image with different areas gets different codes; more than 256 groups; ties; one group when it is the best choice

## 6. Encoder

- [x] 6.1 Define `WebpEncoder`, implement the steps of the design and `ImageEncoder`
- [x] 6.2 Add the requested palette
- [x] 6.3 Run the conformance kit with two decoders, the palette check included
- [x] 6.4 Test: minimal file, layout of gray, opaque and transparent images, exact and inexact 16-bit samples, size limits, smallest candidate written, ties

## 7. Metadata

- [x] 7.1 Write the extended format with `ICCP`, `EXIF` and `XMP `, and the checks
- [x] 7.2 Test: the same bytes read by both decoders, odd lengths, flags of `VP8X`, every error of the spec, a gray profile with gray pixels in every layout and with one colored pixel, same payload with and without metadata

## 8. Tuning and golden hashes

- [x] 8.1 Write the example `compare_webp`, which also accepts PNG files
- [x] 8.2 Choose the work of each effort and preset on generated and real images, and record tables and measurements in the design
- [x] 8.3 Test the compression targets
- [x] 8.4 Record the golden hashes, and check the time of the tests

## 9. Facade and final checks

- [x] 9.1 Add the feature `webp` to `bit-perfect`, enabled by default, with an example that compiles; check in CI the build with each format alone
- [x] 9.2 Test in the facade: both encoders used as `Box<dyn ImageEncoder>`
- [x] 9.3 Update `README.md`, `CONTRIBUTING.md` and `CHANGELOG.md`
- [x] 9.4 Formatting, Clippy, source checks, documentation, and tests in debug, release and with the minimum Rust version all pass

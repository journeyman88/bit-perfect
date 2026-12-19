## 1. Crate and container

- [x] 1.1 Create `bit-perfect-png` with the workspace version, lints and dev-dependencies; check that these build with the minimum Rust version
- [x] 1.2 Write CRC-32 and the chunks: `IHDR`, `PLTE`, `tRNS`, `IDAT` with splitting, `IEND`
- [x] 1.3 Test: CRC on known values, splitting at a limit made small for the test, and a chunk parser for the other tests

## 2. Analysis and forms

- [x] 2.1 Implement the analysis of the pixels for every layout and depth
- [x] 2.2 Implement the list of exact forms and the conversion of the pixels to each, down to 1 bit
- [x] 2.3 Implement the palettes chosen by the encoder, with their orders
- [x] 2.4 Test: every reduction, with an image that allows it and one that misses it by one pixel; transparent color also present as opaque; 1, 2, 4, 16, 17, 256 and 257 colors

## 3. Filters

- [x] 3.1 Implement the five filters and the strategies, with rows processed in groups
- [x] 3.2 Test: filters undone by a simple implementation of the specification, for every pixel size and for the first row; same choices whatever the groups

## 4. Encoder

- [x] 4.1 Define `PngEncoder`, implement the steps of the design and `ImageEncoder`
- [x] 4.2 Run the conformance kit with two decoders, the palette check included
- [x] 4.3 Test: minimal chunks, size limit, smallest candidate written, ties

## 5. Imposed color type

- [x] 5.1 Add `EncodeError::ColorTypeMismatch`, `PngColor`, `with_color` and `with_palette`
- [x] 5.2 Test: for each type, layout independent of the pixels and round trip; position of the first pixel that does not fit, for gray, alpha and depth
- [x] 5.3 Test: an APNG assembled from payloads, with a palette and with 8-bit RGBA, read by the `png` crate

## 6. Metadata

- [x] 6.1 Write `iCCP`, `eXIf` and `iTXt`, with the checks and the limits on color types
- [x] 6.2 Test: the same bytes read by the `png` crate; every error of the spec; gray pixels with an RGB profile; same payload with EXIF and XMP as without
- [x] 6.3 Implement `PixelDensity` and `ColorSpace`, with `pHYs`, `sRGB` and `cICP`
- [x] 6.4 Test: values read by the `png` crate or by the chunk parser; 300 pixels per inch give 11811; invalid values; profile with sRGB; same payload with and without these settings

## 7. Tuning and golden hashes

- [x] 7.1 Write the example `compare_png`, which also accepts PNG files
- [x] 7.2 List the real images used, with source, license and hash, in a document of the repository; the images stay in `test-imgs/`, which git ignores
- [x] 7.3 Choose the candidates of each effort and preset, on generated and real images of every kind the presets name, and record lists and measurements in the design
- [x] 7.4 Test the compression targets
- [x] 7.5 Record the golden hashes, and check the time of the tests

## 8. Facade and final checks

- [x] 8.1 Add the feature `png` to `bit-perfect`, enabled by default, with an example that compiles; check in CI the build without default features
- [x] 8.2 Update `README.md`, `CONTRIBUTING.md` and `CHANGELOG.md`
- [x] 8.3 Formatting, Clippy, source checks, documentation, and tests in debug, release and with the minimum Rust version all pass

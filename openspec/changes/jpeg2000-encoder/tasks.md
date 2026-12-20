## 1. Test tools

- [x] 1.1 Add OpenJPEG to the conformance crate: exact decoding of files and codestreams at 8 and 16 bits, lossless encoding with chosen levels, blocks, tiles and color transform, reading of the ICC profile; check the build with the minimum Rust version
- [x] 1.2 Add `jpeg2000-decoder` as second decoder, with palettes and alpha
- [x] 1.3 Write the strict reader of boxes, markers and packet headers, which reports the tools a file uses
- [x] 1.4 Test: the two decoders give back the images of the kit encoded by OpenJPEG, and the strict reader accepts those files and refuses damaged ones

## 2. Coding of the blocks

- [x] 2.1 Create `bit-perfect-jpeg2000` with the workspace version, lints and dev-dependencies
- [x] 2.2 Write the MQ coder, with the shortest valid ending
- [x] 2.3 Write the three passes over the bit planes, with packed flags
- [x] 2.4 Test: the example sequence of the standard for the MQ coder; blocks decoded by a simple decoder in the tests, for every band, sizes from 1×1 to 64×64 and oblong ones, empty blocks, noise, up to the most planes; every ending decodes to the same samples

## 3. Wavelet, color transform and codestream

- [x] 3.1 Implement the level shift, the reversible color transform and the 5/3 wavelet with any number of levels
- [x] 3.2 Write tag trees, packet headers, markers and a codestream with one tile, and the minimal JP2 container
- [x] 3.3 Test: transforms undone exactly, with sides from 1 to 5 and odd ones, and extreme values of 16 bits; first files read by both decoders and by the strict reader; guard bits raised when needed; same output whatever the threads

## 4. Choice of the settings

- [x] 4.1 Implement the choice of the levels for each component without repeating the work, and the choice between color transform and direct colors
- [x] 4.2 Check that both decoders and other readers at hand accept different levels among components, and tiles with settings of their own; if one fails, stop and ask the maintainer
- [x] 4.3 Implement the sizes of the code blocks and the grids of tiles
- [x] 4.4 Test: the chosen levels are the same as by encoding with each number of levels; different levels among components; sides around the size of the tiles; images larger than one group of tiles; limit on the number of tiles; ties

## 5. Encoder

- [x] 5.1 Define `Jpeg2000Encoder`, implement the exact reductions, the steps of the design and `ImageEncoder`
- [x] 5.2 Add palettes: the boxes, the orders, the competition with direct colors, the requested palette
- [x] 5.3 Run the conformance kit with two decoders, the palette check included
- [x] 5.4 Test: minimal file, every layout with 8 and 16 bits, exact and inexact reductions, gray of 1, 2 and 4 bits, alpha and colors under transparent pixels, payload read as a codestream, smallest candidate written, extended length of a box

## 6. Metadata

- [x] 6.1 Write the ICC profile and the UUID boxes of EXIF and XMP, with the checks, the one on lookup tables included
- [x] 6.2 Test: the same bytes read back, the profile also by OpenJPEG; every error of the spec; gray and RGB profiles with every layout; same payload with and without EXIF and XMP

## 7. Tuning and golden hashes

- [x] 7.1 Write the example `compare_jpeg2000`, which also accepts PNG files
- [x] 7.2 Choose the work of each effort and preset on generated and real images, bypass mode included, and record tables, sizes and times in the design
- [x] 7.3 Test the compression targets
- [x] 7.4 Record the golden hashes, and check the time of the tests

## 8. Facade and final checks

- [x] 8.1 Add the feature `jpeg2000` to `bit-perfect`, enabled by default, with an example that compiles; add it to the CI build with each format alone
- [x] 8.2 Test in the facade: every encoder used as `Box<dyn ImageEncoder>`
- [x] 8.3 Update `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `docs/tuning-images.md` and the list of formats in `openspec/config.yaml`
- [x] 8.4 Formatting, Clippy, source checks, documentation, and tests in debug, release and with the minimum Rust version all pass

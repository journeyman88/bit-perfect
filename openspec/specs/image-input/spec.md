# image-input Specification

## Purpose
What a source image is, what lossless means, and how metadata is handled.
## Requirements
### Requirement: Source image
A source image SHALL consist of a width, a height, a channel layout (gray, gray
with alpha, RGB, or RGB with alpha) and samples of 8 or 16 bits. Samples SHALL
be in row order from the top left, interleaved and without padding. Alpha SHALL
be straight, not premultiplied.

16-bit samples SHALL be given as integer values, so that the byte order of the
machine has no effect.

#### Scenario: Valid image
- **WHEN** an image is created with a number of samples equal to width × height × channels
- **THEN** it is accepted without copying the samples

### Requirement: Validation
Creating a source image SHALL fail with an error if the width or the height is
zero, if the number of samples does not match, or if that number cannot be
represented on the machine.

#### Scenario: Wrong number of samples
- **WHEN** an RGB image of 2×2 pixels is created with 11 samples
- **THEN** creation fails with an error that gives the expected and the actual number

#### Scenario: Empty image
- **WHEN** an image is created with a width of 0
- **THEN** creation fails with an error

### Requirement: Lossless storage
The output SHALL give back exactly the source samples when it is decoded and
converted to the channel layout and bit depth of the source. This includes the color of
fully transparent pixels.

An encoder MAY store the image in a smaller form, such as a palette, fewer
channels or fewer bits, only when the conversion back is exact.

#### Scenario: Color under transparent pixels
- **WHEN** an image has fully transparent pixels with different colors
- **THEN** decoding the output gives the same colors for those pixels

#### Scenario: Exact reduction
- **WHEN** every sample of a 16-bit image is a multiple of 257
- **THEN** the encoder may store 8-bit samples, because each gives back the original when multiplied by 257

### Requirement: Metadata
`encode` SHALL accept an optional ICC profile, EXIF block and XMP packet. It
SHALL store their content unchanged, or return an error if the format cannot
store them for that image. Metadata SHALL never be dropped silently.

`encode_payload` SHALL NOT accept metadata; its documentation SHALL say that
handling it is up to the caller.

#### Scenario: Metadata stored
- **WHEN** an image is encoded with an ICC profile, an EXIF block and an XMP packet
- **THEN** an independent reader extracts the same bytes from the file

#### Scenario: Profile that does not fit
- **WHEN** the ICC profile cannot be stored for that image in the chosen format
- **THEN** the result is an error that names the ICC profile


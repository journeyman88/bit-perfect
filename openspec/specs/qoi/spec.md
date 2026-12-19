# qoi Specification

## Purpose
The QOI encoder: the files and payloads it produces, their size compared with the
reference implementation, the limits of the format and the color space setting.
## Requirements
### Requirement: QOI files
`encode` SHALL write a file that conforms to version 1.0 of the QOI specification: the
header, the chunks and the end marker, with nothing else.

The header SHALL declare 3 channels if every pixel is opaque and 4 otherwise,
whatever the layout of the source.

The encoder SHALL be named `QOI`, with extension `qoi` and media type `image/qoi`. Its
largest width and height SHALL be those that the header can hold, 4294967295.

#### Scenario: Conformance
- **WHEN** the conformance kit runs on the encoder with two independent decoders, one of which is the reference implementation
- **THEN** every check passes

#### Scenario: Opaque image with an alpha channel
- **WHEN** an RGBA image whose pixels are all opaque is encoded
- **THEN** the header declares 3 channels, and the file decodes to the source image

#### Scenario: Gray image
- **WHEN** a gray image is encoded
- **THEN** the header declares 3 channels, and each pixel decodes to three equal samples

### Requirement: Readable by every decoder
The file SHALL NOT depend on points where conforming decoders differ. In particular, an
index chunk SHALL give the position of its color according to the hash of the
specification, and SHALL only refer to a color that an earlier chunk other than a run has
produced, or to the zeros that the table contains at the beginning. Two consecutive
index chunks SHALL NOT refer to the same entry.

#### Scenario: Image that starts with black
- **WHEN** an image starts with opaque black pixels, and black comes back after other colors
- **THEN** the reference implementation and the `qoi` crate both decode the source image

### Requirement: Smallest size
The chunks SHALL be the same bytes that the reference implementation writes: the
shortest chunk for each pixel, and between chunks of the same size its choice.

They SHALL take the fewest bytes possible for the image within the rules of the
previous requirement, with one exception: an image that starts with opaque black MAY take
up to 4 bytes more.

#### Scenario: Comparison with the reference
- **WHEN** an image is encoded by this encoder and by the reference implementation
- **THEN** the chunks are identical

#### Scenario: Comparison with every possible encoding
- **WHEN** a small image is encoded, and the length of its shortest valid sequence of chunks is found by trying them all
- **THEN** the two lengths are equal, or differ by at most 4 bytes if the image starts with opaque black

### Requirement: Effort and presets
Every effort and preset SHALL give the same bytes, since no amount of work can make a
smaller file. The documentation of the encoder SHALL say so.

#### Scenario: Lowest and highest effort
- **WHEN** an image is encoded at efforts 0 and 9, with any preset
- **THEN** the files are identical

### Requirement: Payload
The payload SHALL be the sequence of chunks, without the header and without the end
marker. Its layout SHALL have 8 bits per sample, and SHALL be RGB if every pixel is
opaque and RGBA otherwise.

#### Scenario: File rebuilt from the payload
- **WHEN** a header made from the layout and the end marker are written around the payload
- **THEN** the result is the same file that `encode` gives with the default settings

### Requirement: Color space
The encoder SHALL let the user declare the color space in the header: sRGB with linear
alpha, the default, or all channels linear. The setting SHALL NOT change the payload
or the pixels.

#### Scenario: Linear image
- **WHEN** an image is encoded as linear
- **THEN** the file differs from the default one only in the color space byte

### Requirement: Samples of 16 bits
The encoder SHALL accept an image with 16-bit samples when every sample is a multiple of
257, and store it in 8 bits. Otherwise encoding SHALL return the error for an
unsupported bit depth. Samples SHALL never be rounded.

#### Scenario: Exact reduction
- **WHEN** every sample of a 16-bit image is a multiple of 257
- **THEN** the file is the same as for the corresponding 8-bit image

#### Scenario: Samples that need 16 bits
- **WHEN** one sample of a 16-bit image is not a multiple of 257
- **THEN** the result is an error that gives 16 as the bit depth and 8 as the largest

### Requirement: Metadata
The encoder SHALL return an error that names the kind of metadata when an ICC profile, an
EXIF block or an XMP packet is given, because the format cannot store any.

#### Scenario: Image with a profile
- **WHEN** an image is encoded with an ICC profile, even one that describes sRGB
- **THEN** the result is an error that names the ICC profile

### Requirement: Availability in the facade
The crate `bit-perfect` SHALL offer the encoder behind the feature `qoi`, enabled by
default. Disabling it SHALL remove the encoder and its crate from the build.

#### Scenario: Only one format
- **WHEN** the facade is built with only the feature `qoi`
- **THEN** it compiles without the other encoders


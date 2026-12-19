# webp Specification

## Purpose
The lossless WebP encoder: the files and payloads it produces, its limits, the
palettes that can be imposed, the metadata it stores and its compression targets.
## Requirements
### Requirement: WebP files
`encode` SHALL write a still WebP file with a lossless bitstream (VP8L) that
conforms to RFC 9649. The file SHALL use the simple format when there is no
metadata, and the extended format otherwise. It SHALL contain only the chunks
needed for the image and for the metadata given.

The encoder SHALL be named `WebP`, with extension `webp`, media type `image/webp`
and a largest width and height of 16384. A file that would exceed the size the
format allows SHALL be an error.

#### Scenario: Minimal file
- **WHEN** an image is encoded without metadata
- **THEN** the file contains only the RIFF header and a `VP8L` chunk

#### Scenario: Conformance
- **WHEN** the conformance kit runs on the encoder with two independent decoders, one of which is libwebp
- **THEN** every check passes

#### Scenario: Image too large
- **WHEN** an image is 16385 pixels wide
- **THEN** the result is an error that gives the size of the image and the limit

### Requirement: Payload
The payload SHALL be the content of the `VP8L` chunk, from its signature to its
last byte, without the chunk header and without the padding. Metadata SHALL NOT
change it.

The layout SHALL always have 8 bits per sample, and SHALL be RGB if every pixel is
opaque and RGBA otherwise, also when the payload contains a palette or the source
is gray. The bitstream SHALL declare alpha in the same cases.

#### Scenario: File rebuilt from the payload
- **WHEN** a RIFF header and a `VP8L` chunk are written around the payload
- **THEN** the result is the same file that `encode` gives without metadata

#### Scenario: Gray image
- **WHEN** a gray image is encoded as a payload
- **THEN** its layout is RGB, and each pixel decodes to three equal samples

#### Scenario: Payload and metadata
- **WHEN** an image is encoded with and without metadata
- **THEN** the two files contain the same payload

### Requirement: Samples of 16 bits
The encoder SHALL accept an image with 16-bit samples when every sample is a
multiple of 257, and store it in 8 bits. Otherwise encoding SHALL return the error
for an unsupported bit depth. Samples SHALL never be rounded.

#### Scenario: Exact reduction
- **WHEN** every sample of a 16-bit image is a multiple of 257
- **THEN** the file is the same as for the corresponding 8-bit image

#### Scenario: Samples that need 16 bits
- **WHEN** one sample of a 16-bit image is not a multiple of 257
- **THEN** the result is an error that gives 16 as the bit depth and 8 as the largest

### Requirement: Palettes
The encoder SHALL let the user request a palette. The file SHALL then contain a
color table with exactly the colors of the palette, in the given order.

Without a request, the encoder SHALL decide by itself whether to use a color table,
and with which order.

#### Scenario: Requested palette
- **WHEN** an image that uses two colors is encoded with a requested palette of 20
- **THEN** the color table of the file has the 20 colors in the given order, and the file decodes to the source image

#### Scenario: Few colors
- **WHEN** an image with two colors is encoded without a requested palette
- **THEN** the encoder may store eight pixels in one, and the file decodes to the source image

### Requirement: Metadata
The encoder SHALL store an ICC profile in `ICCP`, before the image, and EXIF and XMP
after it, in this order, in `EXIF` and `XMP `. The extended header SHALL declare
the chunks that are present, and alpha when the image is not opaque.

An RGB profile SHALL be accepted for every image. A gray profile SHALL be accepted
when red, green and blue are equal in every pixel, whatever the layout of the source.
The documentation SHALL say that the pixels of a WebP file are always RGB, so some
readers cannot apply a gray profile.

The encoder SHALL return an error that names the kind of metadata when:
- the ICC profile is not valid, is neither RGB nor gray, or is gray while some pixel
  is not;
- the EXIF block does not start with a TIFF header;
- the XMP packet is not UTF-8 text.

#### Scenario: Metadata read back
- **WHEN** an RGB image is encoded with an RGB profile, an EXIF block and an XMP packet
- **THEN** libwebp and `image-webp` extract the same bytes

#### Scenario: Gray image with a gray profile
- **WHEN** a gray image is encoded with a gray ICC profile
- **THEN** libwebp and `image-webp` extract the same profile, and the payload is the same as without it

#### Scenario: Color image with a gray profile
- **WHEN** an image with one pixel that is not gray is encoded with a gray ICC profile
- **THEN** the result is an error that names the ICC profile and says why

#### Scenario: Metadata of odd length
- **WHEN** an EXIF block has an odd number of bytes
- **THEN** its chunk declares the exact length and is followed by a zero byte

### Requirement: Choice of the smallest
Among the candidates it compresses completely, the encoder SHALL write the one with
the smallest payload. Among equal sizes, the first in the order of the
candidates SHALL win.

#### Scenario: Palette that does not pay off
- **WHEN** two candidates, with and without a palette, are compressed completely and the one without is smaller
- **THEN** the file has no color table

### Requirement: Compression targets
The encoder SHALL respect these limits on the total size of the benchmark images
of the repository, with the preset `Generic`:
- at effort 5 the files SHALL NOT be larger than those of lossless libwebp at level
  6, and at effort 9 than those at level 9, which is its highest;
- the files SHALL NOT get larger from effort 1 to 5 and from 5 to 9;
- at effort 5 the files SHALL NOT be larger than those of the PNG encoder at effort 9.

The comparison SHALL include only images that WebP can store.

#### Scenario: Comparison with libwebp
- **WHEN** the benchmark images are encoded at efforts 1, 5 and 9 and with libwebp
- **THEN** the totals respect the limits

### Requirement: Availability in the facade
The crate `bit-perfect` SHALL offer the encoder behind the feature `webp`, enabled by
default. Disabling it SHALL remove the encoder and its crate from the build.

#### Scenario: Only one format
- **WHEN** the facade is built with only the feature `webp`
- **THEN** it compiles without the PNG encoder


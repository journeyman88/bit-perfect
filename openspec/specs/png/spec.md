# png Specification

## Purpose
The PNG encoder: the files and payloads it produces, the exact reductions of the
image, the color types that can be imposed, the metadata it stores and its
compression targets.
## Requirements
### Requirement: PNG files
`encode` SHALL write a still, non-interlaced PNG file that conforms to the PNG
specification. The file SHALL contain only the chunks needed for the image and
for the metadata given: nothing about the encoder, the time or the color space
that the caller did not supply.

The format SHALL be reported as `PNG`, extension `png`, media type `image/png`,
with a largest width and height of 2147483647.

#### Scenario: Minimal file
- **WHEN** an RGB image with many colors is encoded without metadata
- **THEN** the file contains only the chunks `IHDR`, `IDAT` and `IEND`

#### Scenario: Conformance
- **WHEN** the conformance kit runs on the PNG encoder with two independent decoders
- **THEN** every check passes

### Requirement: Payload
`encode_payload` SHALL return the zlib stream of the filtered rows, which is the
content of the `IDAT` chunks joined in order. The layout SHALL give the values
for `IHDR` and, where they apply, for `PLTE` and `tRNS`.

#### Scenario: Frame of an animation
- **WHEN** the payload of an image is written in the `fdAT` chunks of an APNG whose header comes from the layout of another image encoded with the same imposed color type
- **THEN** an independent decoder shows the source image for that frame

### Requirement: Exact reductions
When no color type is imposed, the encoder SHALL consider every PNG color type
and bit depth that stores the image exactly, and SHALL NOT use any other. It
SHALL recognize:
- 16-bit samples that are all multiples of 257, stored in 8 bits;
- colors that are all gray;
- alpha that is always opaque;
- transparency given by one color, which no opaque pixel has;
- at most 256 distinct colors, stored as a palette;
- gray levels and indices that fit in 1, 2 or 4 bits.

#### Scenario: Two opaque colors
- **WHEN** a large RGBA image contains only two opaque colors
- **THEN** it is stored with 1 bit per pixel

#### Scenario: Transparent pixels of different colors
- **WHEN** an image with more than 256 colors has fully transparent pixels of two different colors
- **THEN** alpha is stored for each pixel, and both colors are kept

#### Scenario: Few gray levels, one transparent
- **WHEN** a large image has four gray levels, and all the pixels of one of them, and no others, are fully transparent
- **THEN** it is stored with 2 bits per pixel, and libpng reads the source image

#### Scenario: Samples that need 16 bits
- **WHEN** one sample of a 16-bit image is not a multiple of 257
- **THEN** the image is stored with 16 bits per sample

### Requirement: Imposed color type
The encoder SHALL have a setting that imposes the form of the stored image:
either a requested palette, or one of gray, gray with alpha, RGB and RGB with
alpha, with 8 or 16 bits per sample.

With an imposed form, the color type, the bit depth, the palette and the
transparent color of the layout SHALL depend only on the setting, never on the
pixels. A type without alpha SHALL have no transparent color. With a palette, the
bit depth SHALL be the smallest of 1, 2, 4 and 8 that can index it whole.

Encoding SHALL return an error that gives the position of the first pixel, in row
order, that the imposed form cannot store exactly.

#### Scenario: Frames with many colors
- **WHEN** two images, one with few colors and one with many, are encoded with 8-bit RGBA imposed
- **THEN** both layouts say RGBA with 8 bits

#### Scenario: Alpha that does not fit
- **WHEN** 8-bit RGB is imposed on an image whose only pixel that is not opaque is at (5, 2)
- **THEN** the result is an error that gives the position (5, 2)

### Requirement: Metadata
The encoder SHALL store an ICC profile in `iCCP`, an EXIF block in `eXIf` and an
XMP packet in `iTXt` with the keyword `XML:com.adobe.xmp`, all before the image
data.

With an RGB profile the file SHALL use a color or palette type; with a gray
profile, a gray type. Encoding SHALL return an error that names the metadata
when:
- the profile is not a valid RGB or gray profile, or its color space does not
  suit the image or the imposed color type;
- the EXIF block does not start with a TIFF header;
- the XMP packet is not UTF-8 text without null characters.

#### Scenario: Gray pixels with an RGB profile
- **WHEN** an RGB image whose pixels are all gray is encoded with an RGB profile
- **THEN** the file uses a color or palette type, and a reader extracts the same profile

#### Scenario: Color image with a gray profile
- **WHEN** an image with colors is encoded with a gray profile
- **THEN** the result is an error that names the ICC profile

### Requirement: Pixel density
The encoder SHALL have a setting for the pixel density, horizontal and vertical,
in pixels per meter or as a ratio without a unit, stored in `pHYs`. Values SHALL
be integers from 1 to 2147483647; others SHALL be rejected when the density is
created. The library SHALL offer an exact integer conversion rule from pixels per
inch: the nearest number of pixels per meter, halves up.

#### Scenario: Scan at 300 pixels per inch
- **WHEN** an image is encoded with a density of 300 pixels per inch
- **THEN** the file declares 11811 pixels per meter in both directions

### Requirement: Declared color space
The encoder SHALL have a setting that declares the color space of the samples
without a profile: either sRGB with a rendering intent, stored in `sRGB`, or the
code points of ITU-T H.273 for primaries, transfer function and range, stored in
`cICP`. It SHALL only declare: samples are never converted.

`cICP` SHALL always declare the matrix coefficients 0, the only value PNG allows.
Encoding SHALL return an error that names the ICC profile when both a profile and
sRGB are given, because PNG does not allow both. A profile and `cICP` together
SHALL be accepted and both stored.

The density and the declared color space SHALL NOT change the payload.

#### Scenario: HDR image
- **WHEN** a 16-bit RGB image is encoded with primaries 9, transfer function 16 and full range
- **THEN** the file has a `cICP` chunk with the values 9, 16, 0 and 1

#### Scenario: Profile and sRGB
- **WHEN** an image is encoded with an ICC profile by an encoder that declares sRGB
- **THEN** the result is an error that names the ICC profile

### Requirement: Choice of the smallest
Among the candidates that it compresses completely, the encoder SHALL write the
one that gives the smallest file, counting palette and transparency. On a tie it
SHALL write the first in a fixed order.

The preset SHALL affect only which candidates are tried and in what order.

#### Scenario: Palette that does not pay off
- **WHEN** a small image can be stored with a palette or with direct colors, both are tried, and the palette with its chunk is larger
- **THEN** the image is stored with direct colors

### Requirement: Compression targets
The encoder SHALL respect these limits over the benchmark images of the
repository, taken as a total, with the preset `Generic`:
- at effort 5 the files SHALL NOT be larger than those of the `png` crate at its
  highest compression with adaptive filters;
- the files SHALL NOT get larger from effort 1 to 5 and from 5 to 9.

#### Scenario: Comparison with the `png` crate
- **WHEN** the benchmark images are encoded at efforts 1, 5 and 9 and with the `png` crate
- **THEN** the totals respect the limits

### Requirement: Availability in the facade
The crate `bit-perfect` SHALL export the PNG encoder when its feature `png` is
enabled, and the feature SHALL be enabled by default.

#### Scenario: Feature disabled
- **WHEN** `bit-perfect` is built without default features
- **THEN** it compiles, and does not depend on `bit-perfect-png`


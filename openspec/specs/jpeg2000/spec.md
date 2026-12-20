# jpeg2000 Specification

## Purpose
The lossless JPEG 2000 encoder: the files and payloads it produces, its exact
reductions, the palettes that can be imposed, the metadata it stores and its
compression targets.
## Requirements
### Requirement: JPEG 2000 files
`encode` SHALL write a JP2 file that conforms to JPEG 2000 Part 1 (ISO/IEC 15444-1,
ITU-T T.800), with one codestream that uses only the reversible wavelet and, where it
helps, the reversible color transform. Nothing SHALL be discarded or quantized. The
file SHALL contain only the boxes needed for the image and for the metadata given, and
the codestream SHALL have no comments.

The encoder SHALL be named `JPEG 2000`, with extension `jp2`, media type `image/jp2`
and a largest width and height of 4294967295.

#### Scenario: Minimal file
- **WHEN** an opaque RGB image is encoded without metadata
- **THEN** the file contains only the signature, file type, JP2 header and codestream boxes, and the header only the image header and the color specification

#### Scenario: Conformance
- **WHEN** the conformance kit runs on the encoder with two independent decoders, one of which is OpenJPEG
- **THEN** every check passes

#### Scenario: Image smaller than the wavelet
- **WHEN** an image is one pixel wide or one pixel high
- **THEN** both decoders give back the source image

### Requirement: Payload
The payload SHALL be the complete codestream, from its SOC marker to its EOC marker,
which is also a valid file without container. EXIF and XMP SHALL NOT change it.

The layout SHALL be gray, gray with alpha, RGB, RGB with alpha, or indexed. The
components of the codestream SHALL be in this order, with the bit depth of the layout.
With an indexed layout the codestream SHALL have one component, the indices, and the
palette SHALL be only in the layout and in the header of the file.

The documentation SHALL say that the codestream alone does not tell which component is
alpha, nor the color space.

#### Scenario: Payload used as a file
- **WHEN** the payload of an RGB image is given to a decoder as a codestream without container
- **THEN** it gives back the source image

#### Scenario: Payload of an image with a palette
- **WHEN** an image is stored with a palette
- **THEN** the payload decodes to the indices, and the layout gives the whole palette

#### Scenario: Payload and metadata
- **WHEN** an image is encoded with and without EXIF and XMP
- **THEN** the two files contain the same codestream

### Requirement: Samples and exact reductions
The encoder SHALL store samples of 8 and 16 bits with their own bit depth. It SHALL use
a smaller form only when the conversion back is exact:
- 8 bits instead of 16, if every sample is a multiple of 257;
- gray instead of RGB, if red, green and blue are equal in every pixel;
- no alpha, if every pixel is opaque;
- gray of 1, 2 or 4 bits, if there is no alpha and the samples allow it;
- a palette, if there are at most 256 colors and the samples fit in 8 bits.

The encoder SHALL NOT mark a single color as transparent: alpha is a component or a
column of the palette.

#### Scenario: Samples that need 16 bits
- **WHEN** one sample of a 16-bit image is not a multiple of 257
- **THEN** the codestream has 16 bits per component, and both decoders give back every sample

#### Scenario: Exact reduction
- **WHEN** every sample of a 16-bit image is a multiple of 257
- **THEN** the file is the same as for the corresponding 8-bit image

#### Scenario: Black and white image
- **WHEN** a gray image has only the samples 0 and 255
- **THEN** it is never stored with more than 1 bit per sample

#### Scenario: Alpha
- **WHEN** an image has pixels that are not opaque
- **THEN** the file declares the channel as straight alpha of the whole image, and the color of fully transparent pixels is preserved

### Requirement: Palettes
The encoder SHALL let the user request a palette. The header of the file SHALL then
contain exactly the colors of the palette, in the given order, and the codestream their
indices.

Without a request, the encoder SHALL decide by itself whether to use a palette, and with
which order. The documentation SHALL say that some readers do not support palettes in
JP2 files.

#### Scenario: Requested palette
- **WHEN** an image that uses two colors is encoded with a requested palette of 20
- **THEN** the palette of the file has the 20 colors in the given order, and the file decodes to the source image

#### Scenario: Color outside the palette
- **WHEN** the image has a color that the requested palette does not contain
- **THEN** the result is the error for a color not in the palette

### Requirement: Metadata
The encoder SHALL store an ICC profile in the color specification of the header, as a
restricted profile, XMP in the UUID box defined by Adobe, and EXIF in the UUID box whose
identifier is the text `JpgTiffExif->JP2`. The UUID boxes SHALL precede the codestream.
The documentation SHALL say that the standard defines no place for EXIF, and that this
one is a convention.

Without a profile the file SHALL declare sRGB, or the gray scale with the same transfer
function.

With an RGB profile the image SHALL be stored as RGB or with a palette; with a gray
profile, as gray. The encoder SHALL return an error that names the kind of metadata
when:
- the profile is not a valid RGB or gray profile, or is gray while some pixel is not;
- the profile is based on lookup tables, which the JP2 format does not allow;
- a requested palette is given together with a gray profile;
- the EXIF block does not start with a TIFF header;
- the XMP packet is not UTF-8 text.

#### Scenario: Metadata read back
- **WHEN** an RGB image is encoded with an RGB matrix profile, an EXIF block and an XMP packet
- **THEN** a reader of the boxes extracts the same bytes, and OpenJPEG gives the same profile

#### Scenario: Gray pixels with an RGB profile
- **WHEN** an RGB image whose pixels are all gray is encoded with an RGB profile
- **THEN** the file has three color channels and the profile

#### Scenario: Profile with lookup tables
- **WHEN** an image is encoded with a profile that contains the tag `A2B0`
- **THEN** the result is an error that names the ICC profile and says why

### Requirement: Choice of the smallest
Among the candidates that it compresses completely, the encoder SHALL write the one that
gives the smallest file, counting the palette. Among equal sizes, the first in the order
of the candidates SHALL win.

#### Scenario: Image without smooth areas
- **WHEN** an image is smaller without wavelet levels than with them, and both are tried
- **THEN** the codestream declares no wavelet levels

#### Scenario: Palette that does not pay off
- **WHEN** two candidates, with and without a palette, are compressed completely and the one without gives the smaller file
- **THEN** the file has no palette

### Requirement: Compression targets
The encoder SHALL respect these limits on the total size of the benchmark images of the
repository, with the preset `Generic`:
- at effort 5 the files SHALL NOT be larger than those of OpenJPEG with its lossless
  defaults: one tile, 5 wavelet levels, code blocks of 64×64;
- at effort 9 the files SHALL NOT be larger than the smallest that OpenJPEG gives for
  each image with 0, 1, 2 and 5 wavelet levels, each with and without the color
  transform;
- the files SHALL NOT get larger from effort 1 to 5 and from 5 to 9.

#### Scenario: Comparison with OpenJPEG
- **WHEN** the benchmark images are encoded at efforts 1, 5 and 9 and with OpenJPEG
- **THEN** the totals respect the limits

### Requirement: Availability in the facade
The crate `bit-perfect` SHALL offer the encoder behind the feature `jpeg2000`, enabled by
default. Disabling it SHALL remove the encoder and its crate from the build.

#### Scenario: Only one format
- **WHEN** the facade is built with only the feature `jpeg2000`
- **THEN** it compiles without the other encoders

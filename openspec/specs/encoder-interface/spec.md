# encoder-interface Specification

## Purpose
The interface common to every format: the complete file, the payload alone, the
information about the format and the errors.
## Requirements
### Requirement: Common interface
Every format SHALL implement the same public trait, `ImageEncoder`. Code that
uses the trait SHALL be able to choose the format at run time and to share an
encoder between threads.

#### Scenario: Format chosen at run time
- **WHEN** a program holds encoders of different formats as `Box<dyn ImageEncoder>`
- **THEN** it can encode the same image with each of them through the same calls

### Requirement: Format information
Every encoder SHALL report the name, file extension and media type of its
format, and the largest width and height it can store.

#### Scenario: Image at the size limit
- **WHEN** an image is larger than the reported maximum width or height
- **THEN** encoding it returns an error that gives the limit

### Requirement: Complete file
`encode` SHALL return a complete file: the container, the payload and the given
metadata. The file SHALL conform to the specification of its format.

#### Scenario: File read by another library
- **WHEN** an independent decoder reads the output of `encode`
- **THEN** it accepts the file and gives the source image

### Requirement: Payload
`encode_payload` SHALL return the compressed image content without its
container, together with a layout that describes it: width, height, bit depth,
color type and, where they apply, the palette and the transparent color.

The payload and its layout SHALL be enough to build a valid file without
reading the source image. Each format SHALL document what its payload is.

#### Scenario: Image reduced to a palette
- **WHEN** the encoder stores an RGBA image as palette indices, with the palette outside the payload
- **THEN** the layout says that the payload is indexed and gives the full palette

#### Scenario: File rebuilt from the payload
- **WHEN** a valid container is written around the payload using only its layout
- **THEN** an independent decoder gives the source image

### Requirement: Same payload in both outputs
The payload inside the file returned by `encode` SHALL be the same bytes that
`encode_payload` returns for the same image and options, provided that the
metadata has no ICC profile. If the container splits the payload into parts, this
applies to the parts joined in order.

An ICC profile MAY change the payload, because it can limit the color types the
file may use.

#### Scenario: Both functions on one image
- **WHEN** an image is passed to `encode`, without an ICC profile, and to `encode_payload`, with the same options
- **THEN** the payload extracted from the file equals the one returned by `encode_payload`

### Requirement: Errors
Encoding SHALL return an error, and no data, when the format cannot store the
image or the metadata exactly. Errors SHALL be of one type common to all
formats, which tells the causes apart. Invalid input SHALL NOT cause a panic.

#### Scenario: Samples too deep for the format
- **WHEN** an image with 16-bit samples that have no exact 8-bit equivalent is encoded in a format limited to 8 bits
- **THEN** the result is an error that says the bit depth is not supported


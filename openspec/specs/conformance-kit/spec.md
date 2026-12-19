# conformance-kit Specification

## Purpose
The checks that every encoder must pass, the images they use and the golden
hashes.
## Requirements
### Requirement: Checks for every encoder
The workspace SHALL provide one set of checks that every encoder runs in its
tests. Over a common set of images, efforts and presets, it SHALL verify that:
- the output is the same with `single_thread` true and false, and when repeated
  or run concurrently;
- the output has the recorded golden hash;
- at least one independent decoder gives the source image;
- the payload in the complete file equals the one from `encode_payload`;
- a file rebuilt from the payload and its layout decodes to the source image.

For an encoder that accepts a palette, it SHALL also verify that a requested
palette is stored whole and in order, and that a color outside it gives an
error.

#### Scenario: Correct encoder
- **WHEN** the kit runs on an encoder that meets the requirements
- **THEN** every check passes

#### Scenario: Output that depends on threading
- **WHEN** the kit runs on an encoder whose output changes with `single_thread`
- **THEN** it fails and names the image and the options

#### Scenario: Lossy encoder
- **WHEN** the kit runs on an encoder that alters the color of transparent pixels
- **THEN** it fails and names the image and the options

### Requirement: Common images
The kit SHALL generate its images with integer arithmetic, identically on every
platform. They SHALL cover every channel layout and bit depth, images one pixel
wide or high, few and many colors, flat areas, gradients, noise, and every kind
of alpha, including color under transparent pixels.

#### Scenario: Same images everywhere
- **WHEN** the images are generated on two platforms
- **THEN** their samples are identical

### Requirement: Golden hashes
Golden hashes SHALL be stored in the repository and SHALL be updated only by an
explicit request. A normal test run SHALL never write them.

#### Scenario: Output changed
- **WHEN** an encoder gives an output different from the recorded one
- **THEN** the test fails and the stored hashes stay as they are

#### Scenario: Missing hash
- **WHEN** a case has no recorded hash
- **THEN** the test fails instead of recording it


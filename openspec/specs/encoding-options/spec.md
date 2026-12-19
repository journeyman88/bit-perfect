# encoding-options Specification

## Purpose
The options common to every format (effort, preset, threading), and the settings
that only some encoders have, such as a palette.
## Requirements
### Requirement: Effort
`effort` SHALL be an integer from 0 to 9 that sets how much work the encoder may
do: 0 is the fastest, 9 the most thorough. A value out of range SHALL be
rejected when it is created.

Each level SHALL correspond to defined amounts of work, never to time. A higher
level SHALL NOT be documented as giving a smaller file for every image.

#### Scenario: Value out of range
- **WHEN** an effort of 10 is created
- **THEN** creation fails

#### Scenario: Every level is lossless
- **WHEN** an image is encoded at each level from 0 to 9
- **THEN** every output decodes to the source image

### Requirement: Preset
`preset` SHALL select the optimization strategy for a kind of image:
- `Generic`: no assumption;
- `Photo`: photographs;
- `Picture`: digital paintings;
- `Graphics`: flat graphics, such as icons, diagrams and screenshots.

A preset SHALL only affect size and speed. Every preset SHALL accept every
image the format can store, and SHALL be lossless.

#### Scenario: Preset that does not match the image
- **WHEN** a photograph is encoded with `Graphics`
- **THEN** encoding succeeds and the output decodes to the source image

### Requirement: Threading
`single_thread` SHALL say whether the encoder must use only the calling thread.
When it is true, the library SHALL NOT start threads or hand work to other
threads. When it is false, the library MAY work in parallel.

`single_thread` SHALL NOT change the result.

#### Scenario: Same result
- **WHEN** an image is encoded with `single_thread` true and then false, the other options being equal
- **THEN** the results are identical

### Requirement: Settings of an encoder
The common options SHALL contain only options that have meaning for every
format. A setting that only some formats support SHALL belong to the encoders of
those formats. An encoder with settings of its own SHALL be usable through the
common interface like any other.

These settings SHALL be among the inputs that determine the output: the same
settings give the same result.

#### Scenario: Configured encoder
- **WHEN** an encoder is created with settings of its own and used as `Box<dyn ImageEncoder>`
- **THEN** its settings apply, and the calls are the same as for any other encoder

### Requirement: Requested palette
An encoder that lets the user request a palette SHALL accept the palette type
shared by all encoders, which holds from 1 to 256 RGBA colors with 8 bits per
channel. Creating an empty or larger palette SHALL fail.

When a palette is requested, the encoder SHALL store the image as indices into
it. It SHALL store the whole palette in the given order, unused and repeated
colors included. A color that is repeated SHALL be stored as its lowest index.

Encoding SHALL return an error when a pixel has no exactly equal color in the
palette. The comparison includes alpha and the color of fully transparent
pixels.

When no palette is requested, the encoder SHALL decide by itself whether to
store the image as indexed, and with which order of colors.

#### Scenario: Order and unused colors
- **WHEN** an image that uses two colors is encoded with a requested palette of four
- **THEN** the file contains the four colors in the given order, and decodes to the source image

#### Scenario: Color not in the palette
- **WHEN** a pixel has a color that the requested palette does not contain
- **THEN** the result is an error that gives the color and the position of the first such pixel in row order

#### Scenario: Several images with one palette
- **WHEN** different images are encoded with the same requested palette in a format that stores the palette outside the payload
- **THEN** their layouts have the same color type, bit depth and palette

### Requirement: Defaults
The options SHALL have defaults: effort 5, preset `Generic`, `single_thread`
false. It SHALL be possible to add options in later versions without breaking
code that compiles today.

#### Scenario: Default options
- **WHEN** an image is encoded with the default options
- **THEN** the result is the same as with effort 5 and preset `Generic` given explicitly


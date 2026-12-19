## Context

`determinism-contract` creates the workspace and sets the rules. This change
adds the interface that the PNG and WebP encoders will implement. pixel-perfect,
the first user, already chooses formats at run time through an internal trait
and needs the extension and the largest side of each format.

## Goals / Non-Goals

**Goals:**
- One interface for PNG and WebP that a format such as JPEG XL can also meet.
- Tests that a new encoder gets almost for free.

**Non-Goals:**
- Any real encoder, and the shared primitives (bit writer, Huffman, match
  finder), which come with the codecs that use them.
- Animations, images in tiles, streaming output, decoding.
- Source images given as indices: the source always holds colors, and a palette
  can be requested from the encoders that support it.
- Color conversion: an ICC profile is stored, never applied.

## Decisions

### The trait is in `bit-perfect-core`

The facade depends on the codecs, and the codecs implement the trait. With the
trait in the facade the dependency would be circular, which Cargo refuses. The
facade re-exports it.

```rust
pub trait ImageEncoder: Send + Sync {
    fn format(&self) -> FormatInfo;

    fn encode(&self, image: ImageView<'_>, metadata: &Metadata<'_>,
              options: &EncodeOptions) -> Result<Vec<u8>, EncodeError>;

    fn encode_payload(&self, image: ImageView<'_>,
                      options: &EncodeOptions) -> Result<EncodedPayload, EncodeError>;
}
```

The trait has no generics or associated types, so it works as
`dyn ImageEncoder`. Settings that only some formats have belong to
the encoder value, not to the common options:

```rust
let encoder: Box<dyn ImageEncoder> = Box::new(PngEncoder::new().with_palette(palette));
```

Alternatives considered: a map of keys and values, whose mistakes appear only at
run time; an associated type for the options, which would prevent
`dyn ImageEncoder`.

### The payload comes with a layout

A VP8L stream describes itself; the zlib stream of a PNG does not. Bytes alone
would be useless when the encoder has chosen a palette or fewer bits.

```rust
pub struct EncodedPayload { pub data: Vec<u8>, pub layout: PayloadLayout }

pub struct PayloadLayout { pub width: u32, pub height: u32, pub bit_depth: u8, pub color: PayloadColor }

pub enum PayloadColor {
    Gray { transparent: Option<u16> },
    GrayAlpha,
    Rgb { transparent: Option<[u16; 3]> },
    Rgba,
    Indexed { palette: Vec<[u8; 4]> },
}
```

The enum rules out meaningless combinations, such as a palette on an RGB
payload. `Indexed` is used only when the palette is outside the payload: a VP8L
stream with an internal palette is `Rgb` or `Rgba`.

### An ICC profile may change the payload

PNG requires an RGB profile on color images and a gray one on gray images. An
RGB image that contains only grays can normally be stored as gray, but not if it
carries an RGB profile. The two functions then choose different color types.

Alternatives considered: never reducing RGB to gray, which costs compression on
every such image; passing metadata to `encode_payload` too, which suggests that
the payload contains it. The exception is limited to ICC profiles and
documented instead.

### Samples are typed

`Samples::U8(&[u8])` or `Samples::U16(&[u16])`, with a separate channel layout.
A byte slice for 16-bit samples would need a byte order convention, easy to get
wrong only on some machines.

### Options

`EncodeOptions` is `#[non_exhaustive]`, with public fields, `Default` and
`with_*` methods, so options can be added later. `Effort` is a type that can
hold only 0-9, so encoders need not check it.

### The palette is a setting of the encoder, with a shared type

PNG and VP8L support a palette for the whole image; other lossless formats, such
as QOI, do not. As a common option it would be one that some formats can only
refuse, and the mistake would appear at run time. As a setting of the encoders
that support it, the compiler finds the mistake.

`Palette` and the function that maps an image to indices are in
`bit-perfect-core`, since two codecs need them, so order, repeated colors and
errors follow the same rules everywhere. The formats differ in where they store
the palette: PNG outside the payload, VP8L inside. The layout therefore reports
`Indexed` for PNG only.

A requested palette is an instruction, not a hint: it is followed even when
another form would be smaller. The bit depth is chosen from the size of the
palette, not from the colors the image uses, so that images encoded with the
same palette have compatible layouts. APNG needs exactly this, because all its
frames share one color type and palette.

### Threading option

`single_thread` stays in the same structure as the other options, for a simple
call, and its documentation says that it never changes the output.

### Errors

One `#[non_exhaustive]` enum for encoding, `EncodeError`, and one for creating
images, efforts and palettes, `InputError`, with
`Display` and `Error` written by hand: too little code to justify a dependency.

### Conformance kit

It is the unpublished crate `bit-perfect-conformance`, a dev-dependency of the
codecs. Each codec supplies functions to decode with an independent library,
extract the payload from a file, and build a file from a payload; if it accepts a
palette, also one to read the palette of a file. The kit does
the rest.

Golden files hold one line per case, with the length and the SHA-256 of the
output and of the payload with its layout; `UPDATE_GOLDEN=1` rewrites them. Hashes keep the
repository small; a differing file can be regenerated from the case name.

The kit is tested on a trivial encoder that stores raw samples, and on variants
of it with deliberate defects that must be detected.

## Risks / Trade-offs

- [The interface is designed before a real encoder] → it is not published until
  PNG and WebP both implement it, and may change until then.
- [The number of cases grows with efforts and presets] → small images for the
  full combination; the others use a few chosen cases.
- [A decoder used for verification may have its own bugs] → two independent
  decoders where available.

## Open Questions

- APNG frames with more than 256 colors in total: a common palette is not
  possible, and `encode_payload` may choose a different color type for each
  frame. A way to impose a true-color layout is left to the PNG change. WebP is
  not affected, because each frame describes itself.
- Color information other than ICC, such as the PNG `cICP` chunk, is left until
  a need appears.

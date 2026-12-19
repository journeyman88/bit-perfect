# bit-perfect

Lossless image encoders in pure Rust whose output is **identical on every
machine**: same version, same image, same options, same bytes, whatever the
number of cores, the instruction set or the operating system.

> **Status:** early stage. PNG is available; lossless WebP comes next.
> Development is planned with
> [OpenSpec](https://github.com/Fission-AI/OpenSpec) (see
> [`openspec/`](openspec/)).

```rust
use bit_perfect::png::PngEncoder;
use bit_perfect::{
    ChannelLayout, Effort, EncodeOptions, ImageEncoder, ImageView, Metadata, Samples,
};

let image = ImageView::new(width, height, ChannelLayout::Rgba, Samples::U8(&pixels))?;
let options = EncodeOptions::default().with_effort(Effort::new(7)?);
let file = PngEncoder::new().encode(image, &Metadata::default(), &options)?;
```

## What is guaranteed

- **Bit-exact:** the output depends only on the library version, the image, its
  metadata and the options. Choosing between one thread and many changes the
  speed, never the bytes.
- **Lossless:** an encoder stores the image exactly or returns an error.

The library only encodes. Its tests check the output with established decoders.

## Options

- **Effort**, from 0 to 9, 5 by default: more work for smaller files.
- **Preset**: generic, photo, picture (digital paintings) or graphics. It says
  what to try first, and every preset accepts every image.
- **Single thread**: for programs that already use every core.

Every encoder gives either a complete file or only its compressed payload, with
the description needed to put it in another container.

## PNG

It accepts 8 and 16 bits per sample, gray or RGB, with or without alpha, and
stores the smallest exact form it finds: fewer bits, gray, no alpha, a palette.
The color type can also be imposed, for readers that need a fixed one.

ICC profiles, EXIF, XMP, the pixel density and the color space are supported.
Interlacing and animations are not.

Sizes and times on 71 [real images](docs/tuning-images.md), 83 megapixels in
all, with a 16-thread processor:

| Encoder | Total, MB | Seconds |
|---|---|---|
| effort 1 | 77.3 | 0.7 |
| effort 5 | 74.7 | 2.7 |
| effort 7 | 71.4 | 7.5 |
| effort 9 | 70.7 | 42.6 |
| libpng 1.6.50, level 6 (one thread) | 80.2 | 12.7 |
| libpng 1.6.50, level 9 (one thread) | 79.2 | 54.5 |
| `png` 0.18, level 9, adaptive filters (one thread) | 79.2 | 52.3 |
| oxipng 10.2, level 2 | 71.6 | 20.0 |
| oxipng 10.2, level 6 | 71.0 | 83.6 |

With one thread, efforts 2 and 5 take 3 and 14 seconds.

## Versions and stable output

The output for an image may change only in releases that Cargo treats as
incompatible: every minor release before 1.0, every major release after it. An
ordinary requirement is therefore enough to keep the same bytes:

```toml
bit-perfect = "0.1" # 0.1.x: same output
```

The one exception is a fix for files that were invalid or not lossless, which
can come in any release. To exclude that too, require an exact version, such as
`"=0.1.0"`. The [changelog](CHANGELOG.md) says which releases change the output.

## License

[Apache-2.0](LICENSE)

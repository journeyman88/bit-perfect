# bit-perfect

Lossless image encoders in pure Rust whose output is **identical on every
machine**: same version, same image, same options, same bytes, whatever the
number of cores, the instruction set or the operating system.

> **Status:** early stage. PNG, lossless WebP and lossless JPEG 2000 are
> available.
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

| Encoder | Total, MB | Seconds, 16 threads | Seconds, one thread |
|---|---|---|---|
| effort 0 | 74.8 | 0.8 | 3.0 |
| effort 1 | 74.4 | 0.9 | 4.1 |
| effort 2 | 74.0 | 1.0 | 4.5 |
| effort 3 | 73.7 | 2.3 | 10.8 |
| effort 4 | 73.5 | 2.5 | 12.1 |
| effort 5 | 71.6 | 5.6 | 25.6 |
| effort 6 | 71.1 | 7.2 | 33.1 |
| effort 7 | 71.0 | 9.7 | 44.3 |
| effort 8 | 70.8 | 22.8 | 116.4 |
| effort 9 | 70.7 | 56.8 | 299.4 |
| libpng 1.6.50, level 6 | 80.2 | – | 12.5 |
| libpng 1.6.50, level 9 | 79.2 | – | 53.1 |
| `png` 0.18, level 9, adaptive filters | 79.2 | – | 50.4 |
| oxipng 10.2, level 2 | 71.6 | 20.1 | 26.5 |
| oxipng 10.2, level 6 | 71.0 | 83.8 | 269.7 |

A dash marks the encoders that use only one thread.

## WebP

Only lossless WebP, whose files are usually smaller than PNG. The format stores 8
bits per sample: an image with 16 is accepted if nothing is lost, and is an error
otherwise. The largest size is 16384×16384. A palette can be imposed.

ICC profiles, EXIF and XMP are supported. Animations are not, and neither are modes
that change the pixels to save space.

Sizes and times on the same images, without the four that need 16 bits:

| Encoder | Total, MB | Seconds, 16 threads | Seconds, one thread |
|---|---|---|---|
| effort 0 | 54.7 | 2.4 | 3.6 |
| effort 1 | 54.2 | 3.0 | 5.7 |
| effort 2 | 53.9 | 3.2 | 7.2 |
| effort 3 | 50.6 | 10.0 | 34.0 |
| effort 4 | 49.4 | 13.2 | 44.8 |
| effort 5 | 48.3 | 23.0 | 87.8 |
| effort 6 | 48.1 | 34.1 | 151.2 |
| effort 7 | 47.9 | 43.3 | 192.7 |
| effort 8 | 47.7 | 64.8 | 308.1 |
| effort 9 | 47.6 | 119.5 | 582.0 |
| libwebp 1.6, lossless level 6 | 50.0 | – | 16.7 |
| libwebp 1.6, lossless level 9 | 48.9 | – | 332.9 |
| our PNG encoder, effort 9 | 63.5 | 53.8 | 290.7 |

A dash marks the encoders that use only one thread.

## JPEG 2000

Only lossless JPEG 2000 (Part 1), as JP2 files or as the codestream alone. It stores 8
and 16 bits per sample. On our images it beats PNG on photographs, paintings and scans,
and above all on photographs with 16 bits; graphics are larger. With 8 bits, WebP is
smaller on every kind of image: choose JPEG 2000 for 16 bits, or where the format is
required. A palette can be imposed, but some programs may not support it.

XMP is supported, and EXIF in the place that other programs use, because the standard
has none. So are ICC profiles, except those with lookup tables, which JP2 files do
not allow.

Sizes and times on the same 71 images as PNG:

| Encoder | Total, MB | Of which the four with 16 bits | Seconds, 16 threads | Seconds, one thread |
|---|---|---|---|---|
| effort 0 | 66.7 | 6.5 | 1.8 | 12.0 |
| effort 1 | 65.2 | 6.5 | 3.1 | 22.4 |
| effort 2 | 64.3 | 6.5 | 6.0 | 45.5 |
| effort 3 | 63.1 | 6.1 | 12.3 | 97.2 |
| effort 4 | 63.1 | 6.1 | 12.3 | 99.1 |
| effort 5 | 63.0 | 6.1 | 14.9 | 116.7 |
| effort 6 | 63.0 | 6.1 | 14.9 | 116.5 |
| effort 7 | 62.8 | 6.1 | 43.4 | 352.6 |
| effort 8 | 62.8 | 6.1 | 64.5 | 526.0 |
| effort 9 | 62.8 | 6.1 | 110.4 | 887.0 |
| OpenJPEG 2.5, lossless defaults | 66.8 | 6.5 | – | 9.5 |
| our PNG encoder, effort 9 | 70.7 | 7.2 | 41.0 | 294.1 |

A dash marks the encoders that use only one thread. Efforts 3 and 4 do the same work, and
so do 5 and 6.

Without the four images with 16 bits, effort 5 gives 56.9 MB and our WebP encoder 48.3 MB.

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

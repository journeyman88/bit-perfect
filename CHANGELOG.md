# Changelog

Every release has an "Output changes" entry: the formats whose output differs
from the previous release, or "none".

## Unreleased

### Output changes

JPEG 2000, PNG, QOI and WebP: first version.

### Added

- The lossless JPEG 2000 encoder, `bit_perfect::jpeg2000::Jpeg2000Encoder`, behind the
  feature `jpeg2000`, which is enabled by default.
- The QOI encoder, `bit_perfect::qoi::QoiEncoder`, behind the feature `qoi`, which is
  enabled by default.
- The lossless WebP encoder, `bit_perfect::webp::WebpEncoder`, behind the feature
  `webp`, which is enabled by default.
- The PNG encoder, `bit_perfect::png::PngEncoder`, behind the feature `png`,
  which is enabled by default.
- The common interface: `ImageEncoder`, source images, options, palettes,
  metadata and errors.
- DEFLATE and zlib compression at efforts 0 to 9, for the use of the encoders.
- The workspace, and the checks that keep the output independent of the machine.

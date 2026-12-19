# Changelog

Every release has an "Output changes" entry: the formats whose output differs
from the previous release, or "none".

## Unreleased

### Output changes

None: there is no encoder yet.

### Added

- The common interface: `ImageEncoder`, source images, options, palettes,
  metadata and errors.
- DEFLATE and zlib compression at efforts 0 to 9, for the use of the encoders.
- The workspace, and the checks that keep the output independent of the machine.

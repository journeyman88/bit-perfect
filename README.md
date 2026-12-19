# bit-perfect

Lossless image encoders in pure Rust whose output is **identical on every
machine**: same version, same image, same options, same bytes, whatever the
number of cores, the instruction set or the operating system.

> **Status:** early stage, no encoder is available yet. PNG and lossless WebP
> come first. Development is planned with
> [OpenSpec](https://github.com/Fission-AI/OpenSpec) (see
> [`openspec/`](openspec/)).

## What is guaranteed

- **Bit-exact:** the output depends only on the library version, the image, its
  metadata and the options. Choosing between one thread and many changes the
  speed, never the bytes.
- **Lossless:** an encoder stores the image exactly or returns an error.

The library only encodes. Its tests check the output with established decoders.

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

## Context

The repository is empty. The rules here constrain every encoder to come, so
they are made checkable now, when they cost little.

The most common causes of output that differs between machines are work split by
core count, floating-point heuristics, hash maps with random iteration order,
and dependencies that change underneath. The last one is the least visible: a
library's `Cargo.lock` is ignored by the projects that use it.

## Goals / Non-Goals

**Goals:**
- A guarantee precise enough to be tested.
- Violations found by tools, not by reviewers, wherever possible.

**Non-Goals:**
- The public API (`core-api`) and any encoder.
- The same output across different versions of the library.
- Constant-time execution, or identical speed or memory use.

## Decisions

### Workspace

```text
crates/
  bit-perfect-core/         common types and shared primitives
  bit-perfect/              facade
  bit-perfect-conformance/  checks and test tools, never published
```

Each codec adds its own crate with its own change. Edition 2024, minimum Rust
1.88 and Apache-2.0, as in pixel-perfect, the first user.

A single crate would make exact versions between crates unnecessary, but
separate crates keep the boundaries between codecs explicit and let a user
depend on one codec.

### Two layers against floating point

A trial with Clippy on Rust 1.95 showed what its lints find:

| Code | Found by |
|---|---|
| `n as f32`, `f64::from(n)` | `disallowed_types` |
| `x * 2.0` with an inferred type | `float_arithmetic` |
| `2.0_f64.log2()` | nothing |
| `let a = 1.5; a as u32` | `default_numeric_fallback` |

Clippy is therefore the first layer, with immediate feedback. The second is a
test that splits the library sources into tokens with `proc-macro2` and rejects
the identifiers `f32` and `f64` and every floating-point literal. Working on
tokens avoids false matches in comments and strings.

The test covers all of `src/`, unit tests included. Tests that need floating
point go in `tests/`.

### Fixed-width integers

Rust has no integer whose width is left to the compiler except `usize` and
`isize`, which follow the pointer width. The same trial showed that Clippy finds
the risky uses around them:

| Code | Found by |
|---|---|
| `let x = 7;` with no other type information | `default_numeric_fallback` |
| `u64 as usize`, `usize as u32` | `cast_possible_truncation` |
| `u32 as i32`, `i32 as u32` | `cast_possible_wrap`, `cast_sign_loss` |
| `isize` | `disallowed_types` |
| `to_ne_bytes`, `from_ne_bytes` | `host_endian_bytes` |
| `n.wrapping_mul(K) >> 7` with `n: usize` | nothing |

`usize` cannot be banned, because slices are indexed with it. The last row is
therefore a rule for review: compute in `u32` or `u64`, and convert to `usize`
only to index. The 32-bit CI job is the safety net.

Where dropping bits is intended, as in a bit writer, one small documented helper
does it, with a local exception to the lint.

### Other banned items

`clippy.toml` also disallows `HashMap` and `HashSet` (random iteration order),
`Instant` and `SystemTime`, and `std::thread::available_parallelism`. An
ordered map or a table with a fixed hash replaces the first two.

Two more rules have no lint and are left to review:
- unstable sorts only where elements that compare equal are identical, because
  the order of equal elements may change with the Rust version;
- explicit `wrapping_*`, `checked_*` or `saturating_*` where overflow is
  possible, because plain operators panic in debug builds and wrap in release.

### Parallel work

Work is split by constants and options, and the results are collected by index.
With one thread the same blocks are processed in sequence. Splitting finely can
cost some compression; trying whole candidates in parallel does not, so it is
preferred.

The scheduling code, and the choice between `rayon` and `std::thread::scope`,
come with the first encoder that needs them.

### Accelerated code

The scalar version of each operation is written first and stays in the code as
the reference. Operations take the instruction set level as an argument, so
tests can run every level the machine supports without a global switch or an
environment variable. None is added by this change.

### Versions

The output may change in every minor release before 1.0, and only in major
releases after it. These are the releases Cargo treats as incompatible, so an
ordinary requirement such as `"0.3"` or `"1"` already keeps the output stable,
except for corrections of wrong files. A user who wants to exclude those too
requires an exact version.

The cost is that after 1.0 a compression improvement has to wait for a major
release, or be offered as something the user must ask for, such as a new option
whose default keeps the old output.

### CI matrix

| Target | What it adds |
|---|---|
| `x86_64-unknown-linux-gnu` | baseline; debug and release; minimum and stable Rust |
| `aarch64-apple-darwin` | ARM, macOS |
| `x86_64-pc-windows-msvc` | Windows |
| `i686-unknown-linux-gnu` | 32-bit pointers |
| `s390x-unknown-linux-gnu`, emulated | big-endian |

Identity across machines is checked by comparing with golden hashes stored in
the repository, so the jobs need not exchange files.

## Risks / Trade-offs

- [The matrix cannot cover every CPU] → integer-only code and the comparison
  with the scalar reference remove the main causes of differences.
- [The emulated big-endian job is slow] → it runs a reduced set of images if
  needed.
- [Integer cost estimates may compress slightly worse than floating-point ones]
  → fixed-point precision can be raised; exactness comes first.
- [Golden hashes get updated without thought] → they change only through an
  explicit command, and any change must appear in the changelog.

## Open Questions

- Whether the crate names are available on crates.io, to be checked before the
  first publication.

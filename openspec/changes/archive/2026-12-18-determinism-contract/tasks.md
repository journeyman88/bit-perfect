## 1. Workspace

- [x] 1.1 Create the workspace with `bit-perfect-core`, `bit-perfect` and `bit-perfect-conformance` (`publish = false`); share version, edition, `rust-version` and license through `[workspace.package]`; require internal crates with `=`
- [x] 1.2 Add `LICENSE`, `.gitignore` and `.gitattributes` (LF line endings, image files as binary)
- [x] 1.3 Test: every published crate has the workspace version, and every dependency between published crates is exact

## 2. Source checks

- [x] 2.1 Configure the Clippy lints and `clippy.toml` as in the design, and apply them to the published crates
- [x] 2.2 Verify that the configured lints reject each sample of the two design tables that they are said to find
- [x] 2.3 Write the token-based check for floating point in `bit-perfect-conformance`, with `proc-macro2`
- [x] 2.4 Test the check on samples: it rejects `f32`, `f64`, `2.0_f64.log2()` and `let a = 1.5;`; it accepts integers, ranges, tuple fields such as `x.0`, comments and strings
- [x] 2.5 Test: the check passes on the `src/` of every published crate

## 3. CI

- [x] 3.1 Add the workflow with formatting, Clippy and the minimum Rust version
- [x] 3.2 Run the tests on every target of the design matrix, in debug and release on x86-64 Linux
- [x] 3.3 Validate the workflow locally as far as possible, and list what only a run on GitHub can confirm

## 4. Documentation

- [x] 4.1 `README.md`: purpose, guarantee, how to pin a version for stable output, project status
- [x] 4.2 `CONTRIBUTING.md`: OpenSpec workflow, rules without a lint (arithmetic in `usize`, unstable sorts, overflow), checks to run
- [x] 4.3 `CHANGELOG.md` with an "Output changes" entry for each release

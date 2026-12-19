## Why

bit-perfect exists to give the same bytes everywhere. That property is easy to
lose and hard to add later, so what it promises, and how it is enforced, must
be settled before the first encoder is written.

## What Changes

- Define the bit-exact guarantee: which inputs determine the output, and what
  must never influence it.
- Ban floating point and platform-dependent integer widths from library code,
  along with the other known sources of nondeterminism, and enforce the ban with automatic checks.
- Define when a release may change the output.
- Require exact versions for every dependency that can affect the output.
- Create the Cargo workspace with the lints and the CI that enforce all this on
  several operating systems and architectures.

No encoder and no public API: the interface comes with `core-api`.

## Capabilities

### New Capabilities

- `bit-exactness`: the guarantee of identical output, the rules the code
  follows to keep it, and the versioning of output changes.

### Modified Capabilities

None.

## Impact

- New workspace: `Cargo.toml`, `clippy.toml`, the crates `bit-perfect-core` and
  `bit-perfect` (empty for now) and an unpublished crate for source checks.
- New CI workflow.
- Runtime dependencies: none.

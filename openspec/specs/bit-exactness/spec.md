# bit-exactness Specification

## Purpose
The guarantee that the output is identical on every machine, the rules the code
follows to keep it, and when a release may change the output.
## Requirements
### Requirement: Identical output
Every encoding function SHALL return exactly the same result for the same
library version, source image, metadata and options that affect the output: the
same bytes and the same description of them, or the same error.

The result SHALL NOT depend on:
- the number of cores or threads, or how the threads are scheduled;
- the instruction set, or the CPU features detected at run time;
- the operating system, the pointer width or the byte order;
- the build profile, or the version of any compiler the library supports;
- time, locale, environment variables, random values or memory addresses;
- earlier or concurrent calls to the library.

Running out of memory is outside this guarantee.

#### Scenario: Different platforms
- **WHEN** the same version encodes the same image with the same options on two supported platforms
- **THEN** the results are identical

#### Scenario: Different thread counts
- **WHEN** the same image is encoded with the same options by one thread and by several threads
- **THEN** the results are identical

#### Scenario: Repeated and concurrent calls
- **WHEN** the same image is encoded several times in one process, in sequence and concurrently
- **THEN** all the results are identical

#### Scenario: Debug and release builds
- **WHEN** the same image is encoded by a debug build and by a release build
- **THEN** the results are identical

### Requirement: Integer-only computation
Library code SHALL NOT use floating-point types, literals or operations.
Estimates such as entropy and bit costs SHALL use integer or fixed-point
arithmetic whose rounding and overflow behavior is defined.

Tests and benchmarks MAY use floating point, provided that they are outside the
library sources.

#### Scenario: Floating-point type in library code
- **WHEN** library code names `f32` or `f64`, or does arithmetic on a floating-point value
- **THEN** the automatic checks fail

#### Scenario: Floating-point literal without arithmetic
- **WHEN** library code contains `2.0_f64.log2()` or `let a = 1.5;`
- **THEN** the automatic checks fail

### Requirement: Fixed-width integers
Every integer that can affect the output SHALL have a type of explicit, fixed
width, such as `u32` or `i64`. This includes costs, counters, hashes, sample
values, sizes written to the file and public parameters other than slice
lengths.

`usize` SHALL be used only for indices, lengths and capacities in memory, and
its width SHALL NOT affect any result. `isize` SHALL NOT be used. A conversion
that can lose information SHALL be explicit about what happens to values that do
not fit, and bytes SHALL be written in a stated byte order.

#### Scenario: Implicit or platform-dependent integer
- **WHEN** library code leaves the type of an integer literal to the default, uses `isize`, or narrows a value with `as`
- **THEN** the automatic checks fail

#### Scenario: Different pointer widths
- **WHEN** the same image is encoded with the same options on a 32-bit and on a 64-bit platform
- **THEN** the results are identical

### Requirement: Work independent of the machine
How work is split into blocks and which candidates are tried SHALL depend only
on the image, the metadata and the options that affect the output. Search
limits SHALL be amounts of work, never elapsed time.

When parallel work produces candidates, the choice among them SHALL NOT depend
on the order in which they finish. Among candidates of equal cost, the one with
the lowest index SHALL win.

#### Scenario: Equal candidates
- **WHEN** two candidates have the same cost and the second finishes first
- **THEN** the first is chosen

#### Scenario: Slow machine
- **WHEN** an image is encoded on a machine under heavy load
- **THEN** the result is the same as on an idle machine

### Requirement: Accelerated code matches the scalar reference
Every operation with an accelerated implementation SHALL also have a scalar
implementation, which defines the correct result. Every accelerated
implementation SHALL give the same result as the scalar one for every input.

#### Scenario: Accelerated implementation
- **WHEN** an operation runs on the same input through the scalar implementation and through each accelerated one the machine supports
- **THEN** all the results are identical

### Requirement: Output changes and versions
The output for an image that was already encoded correctly SHALL change only in
a release that increases the minor version before 1.0, or the major version from
1.0 on.

Any release MAY change the output where the previous output was invalid or did
not decode to the source image.

The changelog SHALL state, for every release, whether the output changed and
for which formats.

#### Scenario: Better compression before 1.0
- **WHEN** an improvement makes some files smaller and the current version is 0.y.z
- **THEN** it ships in version 0.(y+1).0 or later, and the changelog says which formats changed

#### Scenario: Better compression from 1.0 on
- **WHEN** an improvement makes some files smaller and the current version is x.y.z, with x at least 1
- **THEN** it ships in version (x+1).0.0 or later, and the changelog says which formats changed

#### Scenario: Correction of a wrong file
- **WHEN** a fix changes only outputs that were invalid or not lossless
- **THEN** it may ship in any release, patches included, and the changelog says so

### Requirement: Dependencies that affect the output
The output of a given library version SHALL NOT change because Cargo resolved a
different dependency version, or because another crate enabled a feature of a
dependency.

The crates of the workspace SHALL be released together with the same version and
SHALL require each other at exactly that version. A third-party runtime
dependency that can affect the output SHALL be required at an exact version.

#### Scenario: Internal crates
- **WHEN** a user depends on the facade at a given version
- **THEN** Cargo can resolve only the same version of the other bit-perfect crates

#### Scenario: Format features
- **WHEN** a build enables one more format
- **THEN** the output of the other formats does not change


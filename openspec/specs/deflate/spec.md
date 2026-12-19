# deflate Specification

## Purpose
The internal DEFLATE and zlib compressor used by the encoders: what it produces,
its options, its limits on work and expansion, and its compression targets.
## Requirements
### Requirement: Compressed formats
The library SHALL compress any sequence of bytes, the empty one included, either
to a raw DEFLATE stream (RFC 1951) or to a zlib stream (RFC 1950). Compression
SHALL NOT fail or panic for any input that fits in memory.

#### Scenario: Round trip
- **WHEN** any bytes are compressed in either format, at any effort
- **THEN** independent decompressors give back the same bytes

#### Scenario: Empty input
- **WHEN** an empty sequence is compressed
- **THEN** the output is a valid stream that decompresses to nothing

### Requirement: Strict decoders
Every Huffman code in the output SHALL be complete, including the distance code
of a block with one distance or none. The stream SHALL have no data after the
final block, and unused bits in its last byte SHALL be zero.

#### Scenario: Block without matches
- **WHEN** the input has no repetition and a block uses dynamic codes
- **THEN** its distance code is complete, and strict decoders accept the stream

### Requirement: Options
Compression SHALL take an effort from 0 to 9 and `single_thread`, with the same
meaning and defaults as the common encoding options.

#### Scenario: Number of threads
- **WHEN** an input large enough to be split is compressed with `single_thread`, and with 1, 2, 3 and 8 threads available
- **THEN** all the outputs are identical

#### Scenario: Calling thread only
- **WHEN** an input is compressed with `single_thread`
- **THEN** no work runs on another thread

### Requirement: Limited expansion
For input that cannot be compressed, the raw stream SHALL be at most 5 bytes
longer than the input for every block of 65535 bytes or part of it, plus 5 bytes
for every segment the input is split into and 8 bytes in total.

#### Scenario: Random bytes
- **WHEN** random bytes are compressed at any effort
- **THEN** the length of the output is within the limit

### Requirement: Limited work
At every effort, the work done for each byte of input SHALL have a fixed upper
limit, so that the total grows linearly with the length of the input whatever
its content.

#### Scenario: Hostile input
- **WHEN** inputs made to slow down the search, such as long runs, short periods and many equal prefixes, are compressed at two lengths, one double the other
- **THEN** the count of search steps per byte stays within the limit of the effort

### Requirement: Compression targets
The compressor SHALL respect these limits over the benchmark data of the
repository, taken as a total:
- the output at effort 5 SHALL NOT be larger than that of zlib at level 6;
- the output at effort 9 SHALL NOT be larger than that of zlib at level 9;
- the output SHALL NOT get larger from effort 1 to 5 and from 5 to 9.

#### Scenario: Comparison with zlib
- **WHEN** the benchmark data is compressed at efforts 1, 5 and 9 and with zlib
- **THEN** the totals respect the three limits


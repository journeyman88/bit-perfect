## 1. Primitives in `bit-perfect-core`

- [x] 1.1 Create the `#[doc(hidden)]` module for the primitives and write the bit writer, including the joining of sequences that end at any bit
- [x] 1.2 Test the bit writer: every width, byte alignment, and joining at each of the 8 offsets compared with writing directly
- [x] 1.3 Implement length-limited Huffman codes: package-merge, canonical codes, reversed bits, completion of codes with fewer than two symbols
- [x] 1.4 Test Huffman: codes are complete and within the limit, lengths are optimal compared with an exhaustive search, extreme frequencies reach the limit, zero and one symbol
- [x] 1.5 Implement the fixed-point logarithm and bit costs
- [x] 1.6 Test costs: exact on powers of two, never decreasing, recorded values
- [x] 1.7 Add `rayon` and the helper for parallel work
- [x] 1.8 Test the helper: results in order with pools of 1, 2, 3 and 8 threads; with `single_thread`, every item runs on the calling thread, also when called from inside a pool

## 2. Test data and references

- [x] 2.1 Add the byte sequences of the design to `bit-perfect-conformance`, with recorded hashes
- [x] 2.2 Create the module `deflate` in `bit-perfect-core` with the dev-dependencies, and a round-trip function that uses the three decompressors
- [x] 2.3 Verify that the dev-dependencies in C build with the minimum Rust version, and that the normal dependencies of the published crates include no C code

## 3. Basic compressor

- [x] 3.1 Define the API and `DeflateOptions`; write stored and fixed blocks, the zlib header and Adler-32
- [x] 3.2 Write dynamic blocks, with the encoding of code lengths, and the choice of the cheapest form
- [x] 3.3 Implement the match finder with hash chains and its limits, and greedy and lazy parsing
- [x] 3.4 Implement block splitting by estimated cost, in order
- [x] 3.5 Test: round trip of all the data at efforts 0 to 6 in both formats; complete codes in blocks without matches; final bits at zero; limited expansion

## 4. Segments

- [x] 4.1 Split the input into segments that can refer to the bytes before them, and join the pieces, stored blocks included
- [x] 4.2 Test: matches that reach into the previous segment, stored blocks at every bit offset, lengths around the segment limit
- [x] 4.3 Test: identical output with `single_thread` and with pools of 1, 2, 3 and 8 threads

## 5. High efforts

- [x] 5.1 Implement the search of all useful lengths and minimum-cost parsing with repeated passes
- [x] 5.2 Implement block splitting that joins the best pair first
- [x] 5.3 Test: round trip of all the data at efforts 7 to 9
- [x] 5.4 Test: steps per byte within the limit at every effort, on hostile input at two lengths

## 6. Tuning and golden hashes

- [x] 6.1 Write the comparison tool
- [x] 6.2 Choose the constants of each effort and the segment lengths, and record in the design the values, the reasons and the measurements
- [x] 6.3 Test the compression targets against zlib
- [x] 6.4 Record the golden hashes for all the data and efforts

## 7. Final checks

- [x] 7.1 Document the module with an example that compiles; update the layout in `CONTRIBUTING.md` and the changelog
- [x] 7.2 Formatting, Clippy, source checks, documentation, and tests in debug, release and with the minimum Rust version all pass
- [x] 7.3 Update the CI if the C dev-dependencies need it, and list what only a run on GitHub can confirm

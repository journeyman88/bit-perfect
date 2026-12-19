// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Decompression with three independent libraries.

use flate2::{Decompress, FlushDecompress, Status};
use libdeflater::Decompressor;

/// How the compressed data is wrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// RFC 1951.
    Deflate,
    /// RFC 1950.
    Zlib,
}

/// Checks that every library decompresses `compressed` to `expected`, and that
/// nothing follows the stream.
pub fn check(compressed: &[u8], format: Format, expected: &[u8]) -> Result<(), String> {
    let zlib = format == Format::Zlib;

    let result = if zlib {
        miniz_oxide::inflate::decompress_to_vec_zlib(compressed)
    } else {
        miniz_oxide::inflate::decompress_to_vec(compressed)
    };
    let data = result.map_err(|e| format!("miniz_oxide: {e}"))?;
    compare("miniz_oxide", &data, expected)?;

    // One byte more than needed, to notice a longer output.
    let mut data = vec![0; expected.len() + 1];
    let mut decompressor = Decompressor::new();
    let result = if zlib {
        decompressor.zlib_decompress(compressed, &mut data)
    } else {
        decompressor.deflate_decompress(compressed, &mut data)
    };
    let len = result.map_err(|e| format!("libdeflate: {e}"))?;
    compare("libdeflate", &data[..len], expected)?;

    data.fill(0);
    let mut inflate = Decompress::new(zlib);
    let status = inflate
        .decompress(compressed, &mut data, FlushDecompress::Finish)
        .map_err(|e| format!("zlib: {e}"))?;
    if status != Status::StreamEnd {
        return Err(format!("zlib: the stream does not end: {status:?}"));
    }
    let len = usize::try_from(inflate.total_out()).expect("fits in memory");
    compare("zlib", &data[..len], expected)?;
    if inflate.total_in() != compressed.len() as u64 {
        return Err("there is data after the stream".into());
    }
    Ok(())
}

fn compare(name: &str, actual: &[u8], expected: &[u8]) -> Result<(), String> {
    if actual == expected {
        return Ok(());
    }
    let same = actual.iter().zip(expected).take_while(|(a, b)| a == b);
    Err(format!(
        "{name}: {} bytes instead of {}, different from byte {}",
        actual.len(),
        expected.len(),
        same.count()
    ))
}

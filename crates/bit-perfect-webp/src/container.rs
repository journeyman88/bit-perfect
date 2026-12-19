// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The file around the compressed image.

use bit_perfect_core::{EncodeError, Metadata};

/// The largest size that the header can declare.
const MAX_SIZE: u32 = u32::MAX - 9;

const ICC_FLAG: u8 = 0x20;
const ALPHA_FLAG: u8 = 0x10;
const EXIF_FLAG: u8 = 0x08;
const XMP_FLAG: u8 = 0x04;

/// A file with the payload and the metadata, in the simple format if there is
/// no metadata.
///
/// # Errors
///
/// [`EncodeError::OutputTooLarge`] if the format does not allow the size.
pub fn file(
    payload: &[u8],
    (width, height): (u32, u32),
    has_alpha: bool,
    metadata: &Metadata<'_>,
) -> Result<Vec<u8>, EncodeError> {
    let mut chunks: Vec<(&[u8; 4], &[u8])> = Vec::new();
    let mut flags = if has_alpha { ALPHA_FLAG } else { 0 };
    let mut header = [0_u8; 10];
    if let Some(profile) = metadata.icc_profile {
        flags |= ICC_FLAG;
        chunks.push((b"ICCP", profile));
    }
    chunks.push((b"VP8L", payload));
    if let Some(exif) = metadata.exif {
        flags |= EXIF_FLAG;
        chunks.push((b"EXIF", exif));
    }
    if let Some(xmp) = metadata.xmp {
        flags |= XMP_FLAG;
        chunks.push((b"XMP ", xmp));
    }
    if chunks.len() > 1 {
        header[0] = flags;
        header[4..7].copy_from_slice(&(width - 1).to_le_bytes()[..3]);
        header[7..10].copy_from_slice(&(height - 1).to_le_bytes()[..3]);
        chunks.insert(0, (b"VP8X", &header));
    }
    let size = declared_size(chunks.iter().map(|(_, data)| data.len() as u64))
        .ok_or(EncodeError::OutputTooLarge)?;

    let mut file = Vec::with_capacity((size as usize).saturating_add(8));
    file.extend(b"RIFF");
    file.extend(size.to_le_bytes());
    file.extend(b"WEBP");
    for (name, data) in chunks {
        file.extend(name);
        let length = u32::try_from(data.len()).map_err(|_| EncodeError::OutputTooLarge)?;
        file.extend(length.to_le_bytes());
        file.extend(data);
        if !data.len().is_multiple_of(2) {
            file.push(0);
        }
    }
    Ok(file)
}

/// The size for the header of a file with chunks of these lengths, if the
/// format allows it.
fn declared_size(lengths: impl Iterator<Item = u64>) -> Option<u32> {
    let mut size = 4_u64;
    for length in lengths {
        size = size.checked_add(length.checked_next_multiple_of(2)?)?;
        size = size.checked_add(8)?;
    }
    u32::try_from(size).ok().filter(|&size| size <= MAX_SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_has_a_limit() {
        let max = u64::from(MAX_SIZE) - 12;
        let size = |lengths: &[u64]| declared_size(lengths.iter().copied());
        assert_eq!(size(&[max]), Some(u32::MAX - 9));
        assert_eq!(size(&[max - 1]), Some(u32::MAX - 9));
        assert_eq!(size(&[max + 1]), None);
        assert_eq!(size(&[u64::MAX, 1]), None);
        assert_eq!(size(&[1, 2]), Some(4 + 10 + 10));
    }
}

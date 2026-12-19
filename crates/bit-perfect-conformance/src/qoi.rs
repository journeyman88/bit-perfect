// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! `qoi.h`, the reference implementation of QOI.

use std::ffi::{c_int, c_uchar, c_uint, c_void};

use bit_perfect_core::ChannelLayout;

use crate::images::{Image, SampleBuf};

/// `qoi_desc`.
#[repr(C)]
#[derive(Default)]
struct Description {
    width: c_uint,
    height: c_uint,
    channels: c_uchar,
    color_space: c_uchar,
}

unsafe extern "C" {
    fn qoi_encode(
        data: *const c_void,
        description: *const Description,
        length: *mut c_int,
    ) -> *mut c_void;
    fn qoi_decode(
        data: *const c_void,
        size: c_int,
        description: *mut Description,
        channels: c_int,
    ) -> *mut c_void;
    fn bp_qoi_free(data: *mut c_void);
}

/// Copies and frees what the C functions return.
///
/// # Safety
///
/// `data` is null, or was returned by them and has `length` bytes.
unsafe fn take(data: *mut c_void, length: usize) -> Option<Vec<u8>> {
    if data.is_null() {
        return None;
    }
    // SAFETY: the caller promises that the bytes exist, and that nobody else
    // frees them.
    unsafe {
        let copy = std::slice::from_raw_parts(data.cast::<u8>(), length).to_vec();
        bp_qoi_free(data);
        Some(copy)
    }
}

/// Decodes a file, with the channels that its header declares. It does not
/// check the end of the file.
pub fn decode(file: &[u8]) -> Result<Image, String> {
    let size = c_int::try_from(file.len()).map_err(|e| e.to_string())?;
    // The reference reads the chunks without checking where the file ends.
    crate::qoi_chunks::read(file)?;
    let mut description = Description::default();
    // SAFETY: the pointer and the size describe `file`, whose chunks are
    // complete, and the description can be written.
    let data = unsafe { qoi_decode(file.as_ptr().cast(), size, &mut description, 0) };
    let Description {
        width,
        height,
        channels,
        ..
    } = description;
    let length = width as usize * height as usize * usize::from(channels);
    // SAFETY: after a success the data has this many bytes.
    let samples = unsafe { take(data, length) }.ok_or("qoi.h cannot decode the file")?;
    Ok(Image {
        width,
        height,
        layout: if channels == 3 {
            ChannelLayout::Rgb
        } else {
            ChannelLayout::Rgba
        },
        samples: SampleBuf::U8(samples),
    })
}

/// Encodes an RGB or RGBA image of 8 bits per sample.
pub fn encode(image: &Image) -> Result<Vec<u8>, String> {
    let SampleBuf::U8(samples) = &image.samples else {
        return Err("8 bits per sample are needed".into());
    };
    let channels = image.layout.channels();
    if channels < 3 {
        return Err("three channels are needed".into());
    }
    let expected = image.width as usize * image.height as usize * usize::from(channels);
    assert_eq!(samples.len(), expected);
    let description = Description {
        width: image.width,
        height: image.height,
        channels,
        color_space: 0,
    };
    let mut length = 0;
    // SAFETY: `samples` has the size described, and the length can be written.
    let data = unsafe { qoi_encode(samples.as_ptr().cast(), &description, &mut length) };
    let length = usize::try_from(length).map_err(|e| e.to_string())?;
    // SAFETY: the function wrote the length of the data it returns.
    unsafe { take(data, length) }.ok_or_else(|| "qoi.h cannot encode the image".into())
}

/// The same image as 8-bit RGB if it is opaque, or RGBA, if 8 bits are
/// enough: a form that [`encode`] accepts.
pub fn prepare(image: &Image) -> Option<Image> {
    if !image.fits_8_bits() {
        return None;
    }
    let pixels: Vec<[u8; 4]> = image
        .rgba16()
        .iter()
        .map(|p| p.map(|v| v.to_be_bytes()[0]))
        .collect();
    let channels = if pixels.iter().all(|p| p[3] == 255) {
        3
    } else {
        4
    };
    Some(Image {
        layout: if channels == 3 {
            ChannelLayout::Rgb
        } else {
            ChannelLayout::Rgba
        },
        samples: SampleBuf::U8(
            pixels
                .iter()
                .flat_map(|p| &p[..channels])
                .copied()
                .collect(),
        ),
        ..image.clone()
    })
}

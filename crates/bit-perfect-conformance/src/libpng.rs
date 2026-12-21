// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! libpng, the reference implementation of PNG.

use std::ffi::{CStr, c_char, c_int};
use std::ptr;

use bit_perfect_core::ChannelLayout;
// Links the library that libpng.c calls.
use libpng_sys as _;

use crate::images::{Image, SampleBuf};

/// Keep equal to the structure in libpng.c.
#[repr(C)]
struct State {
    width: u32,
    height: u32,
    channels: u32,
    bit_depth: u32,
    data: *mut u8,
    length: usize,
    capacity: usize,
    input: *const u8,
    input_length: usize,
    message: [c_char; 256],
}

unsafe extern "C" {
    fn bp_png_decode(state: *mut State) -> c_int;
    fn bp_png_encode(state: *mut State, level: c_int) -> c_int;
    fn bp_png_free(state: *mut State);
}

impl State {
    fn new(input: &[u8]) -> Self {
        Self {
            width: 0,
            height: 0,
            channels: 0,
            bit_depth: 0,
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
            input: input.as_ptr(),
            input_length: input.len(),
            message: [0; 256],
        }
    }

    /// Runs a function of libpng.c and returns the bytes it gives.
    fn run(&mut self, function: impl FnOnce(*mut Self) -> c_int) -> Result<Vec<u8>, String> {
        if function(self) != 0 {
            // SAFETY: snprintf always ends the message with a zero, and the
            // array starts full of them.
            let message = unsafe { CStr::from_ptr(self.message.as_ptr()) };
            return Err(message.to_string_lossy().into_owned());
        }
        // SAFETY: after a success, `data` points to `length` initialized bytes.
        Ok(unsafe { std::slice::from_raw_parts(self.data, self.length) }.to_vec())
    }
}

impl Drop for State {
    fn drop(&mut self) {
        // SAFETY: `data` is null or comes from malloc.
        unsafe { bp_png_free(self) }
    }
}

/// Decodes a PNG file. Palettes, transparent colors and less than 8 bits are
/// expanded; a warning of libpng is an error.
pub fn decode(file: &[u8]) -> Result<Image, String> {
    let mut state = State::new(file);
    // SAFETY: the state describes `file`, which outlives the call.
    let data = state.run(|state| unsafe { bp_png_decode(state) })?;
    if state.input_length != 0 {
        return Err("there is data after the image".into());
    }
    let samples = if state.bit_depth == 16 {
        let pairs = data.as_chunks().0.iter();
        SampleBuf::U16(pairs.map(|&p| u16::from_be_bytes(p)).collect())
    } else {
        SampleBuf::U8(data)
    };
    Ok(Image {
        width: state.width,
        height: state.height,
        layout: match state.channels {
            1 => ChannelLayout::Gray,
            2 => ChannelLayout::GrayAlpha,
            3 => ChannelLayout::Rgb,
            4 => ChannelLayout::Rgba,
            other => return Err(format!("{other} channels")),
        },
        samples,
    })
}

/// Encodes an image in its own color type, with a compression level from 0 to
/// 9 and a filter chosen for each row.
pub fn encode(image: &Image, level: u8) -> Result<Vec<u8>, String> {
    Prepared::new(image).encode(level)
}

/// An image in the form that libpng takes, so that a comparison of speed can
/// leave out the conversion.
pub struct Prepared {
    width: u32,
    height: u32,
    channels: u32,
    bit_depth: u32,
    /// Big-endian.
    bytes: Vec<u8>,
}

impl Prepared {
    #[must_use]
    pub fn new(image: &Image) -> Self {
        // Checks that the number of samples matches the size.
        let _ = image.view();
        let (bytes, bit_depth) = match &image.samples {
            SampleBuf::U8(samples) => (samples.clone(), 8),
            SampleBuf::U16(samples) => {
                let bytes = samples.iter().flat_map(|v| v.to_be_bytes());
                (bytes.collect(), 16)
            }
        };
        Self {
            width: image.width,
            height: image.height,
            channels: image.layout.channels().into(),
            bit_depth,
            bytes,
        }
    }

    /// Like [`encode`].
    pub fn encode(&self, level: u8) -> Result<Vec<u8>, String> {
        let mut state = State::new(&self.bytes);
        (state.width, state.height) = (self.width, self.height);
        (state.channels, state.bit_depth) = (self.channels, self.bit_depth);
        // SAFETY: `bytes` has every row of the image described, and outlives
        // the call.
        state.run(|state| unsafe { bp_png_encode(state, level.min(9).into()) })
    }
}

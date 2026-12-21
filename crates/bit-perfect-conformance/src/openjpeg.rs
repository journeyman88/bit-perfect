// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! OpenJPEG, a reference implementation of JPEG 2000.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::MaybeUninit;
use std::ptr;

use openjpeg_sys as ffi;

use crate::images::{Image, SampleBuf};
use crate::jpeg2000::Planes;

/// How to encode an image without losses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Wavelet levels. Fewer are used if the image is too small.
    pub levels: u8,
    /// Width and height of the code blocks.
    pub block: (u16, u16),
    /// Side of the tiles.
    pub tile: Option<u32>,
    pub color_transform: bool,
    /// Skip the arithmetic coder in the lowest planes.
    pub bypass: bool,
    /// A JP2 file, not only a codestream.
    pub container: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            levels: 5,
            block: (64, 64),
            tile: None,
            color_transform: true,
            bypass: false,
            container: true,
        }
    }
}

/// Bytes in memory that the library reads or writes.
struct Memory {
    data: Vec<u8>,
    position: usize,
    /// When writing, a jump can go beyond the end.
    is_input: bool,
}

const END: usize = usize::MAX;

unsafe extern "C" fn read(buffer: *mut c_void, length: usize, user: *mut c_void) -> usize {
    // SAFETY: `user` is the `Memory` given when the stream was made, and
    // `buffer` has room for `length` bytes.
    unsafe {
        let memory = &mut *user.cast::<Memory>();
        let length = length.min(memory.data.len() - memory.position);
        if length == 0 {
            return END;
        }
        let from = memory.data.as_ptr().add(memory.position);
        ptr::copy_nonoverlapping(from, buffer.cast(), length);
        memory.position += length;
        length
    }
}

unsafe extern "C" fn write(buffer: *mut c_void, length: usize, user: *mut c_void) -> usize {
    // SAFETY: as above, and `buffer` has `length` bytes.
    unsafe {
        let memory = &mut *user.cast::<Memory>();
        let end = memory.position + length;
        if memory.data.len() < end {
            memory.data.resize(end, 0);
        }
        let from = std::slice::from_raw_parts(buffer.cast::<u8>(), length);
        memory.data[memory.position..end].copy_from_slice(from);
        memory.position = end;
        length
    }
}

unsafe extern "C" fn skip(length: i64, user: *mut c_void) -> i64 {
    // SAFETY: as above.
    let memory = unsafe { &mut *user.cast::<Memory>() };
    let target = i64::try_from(memory.position).map(|p| p + length);
    match target.map(usize::try_from) {
        Ok(Ok(target)) => {
            memory.position = target;
            if memory.is_input {
                memory.position = target.min(memory.data.len());
            }
            length
        }
        _ => -1,
    }
}

unsafe extern "C" fn seek(position: i64, user: *mut c_void) -> c_int {
    // SAFETY: as above.
    let memory = unsafe { &mut *user.cast::<Memory>() };
    match usize::try_from(position) {
        Ok(position) if !memory.is_input || position <= memory.data.len() => {
            memory.position = position;
            1
        }
        _ => 0,
    }
}

unsafe extern "C" fn message(text: *const c_char, user: *mut c_void) {
    // SAFETY: `user` is the `Messages` given with this function, and the text
    // ends with a zero.
    unsafe {
        let text = CStr::from_ptr(text).to_string_lossy();
        (*user.cast::<Messages>()).0.push(text.trim().to_owned());
    }
}

/// Warnings and errors.
#[derive(Default)]
struct Messages(Vec<String>);

/// A codec, a stream and an image, freed together.
struct Session {
    codec: *mut ffi::opj_codec_t,
    stream: *mut ffi::opj_stream_t,
    image: *mut ffi::opj_image_t,
    memory: Box<Memory>,
    messages: Box<Messages>,
}

impl Session {
    fn new(codec: *mut ffi::opj_codec_t, data: Vec<u8>, is_input: bool) -> Self {
        let mut session = Self {
            codec,
            stream: ptr::null_mut(),
            image: ptr::null_mut(),
            memory: Box::new(Memory {
                data,
                position: 0,
                is_input,
            }),
            messages: Box::default(),
        };
        let length = session.memory.data.len() as u64;
        let messages = ptr::from_mut(session.messages.as_mut()).cast();
        // SAFETY: the memory and the messages are boxed, so they do not move,
        // and they are freed after the codec and the stream.
        unsafe {
            ffi::opj_set_warning_handler(codec, Some(message), messages);
            ffi::opj_set_error_handler(codec, Some(message), messages);
            let stream = ffi::opj_stream_default_create(is_input.into());
            let memory = ptr::from_mut(session.memory.as_mut()).cast();
            ffi::opj_stream_set_user_data(stream, memory, None);
            ffi::opj_stream_set_user_data_length(stream, length);
            ffi::opj_stream_set_read_function(stream, Some(read));
            ffi::opj_stream_set_write_function(stream, Some(write));
            ffi::opj_stream_set_skip_function(stream, Some(skip));
            ffi::opj_stream_set_seek_function(stream, Some(seek));
            session.stream = stream;
        }
        session
    }

    fn check(&self, step: &str, success: c_int) -> Result<(), String> {
        if success != 0 && self.messages.0.is_empty() {
            return Ok(());
        }
        Err(format!("{step}: {}", self.messages.0.join("; ")))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: each was made by the library or is null, and is not used
        // any more.
        unsafe {
            if !self.image.is_null() {
                ffi::opj_image_destroy(self.image);
            }
            ffi::opj_stream_destroy(self.stream);
            ffi::opj_destroy_codec(self.codec);
        }
    }
}

/// What the library reads from a file or a codestream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub planes: Planes,
    pub icc_profile: Option<Vec<u8>>,
}

/// Decodes a file or a codestream. A warning is an error.
pub fn read_all(data: &[u8]) -> Result<Decoded, String> {
    let format = if data.starts_with(&[0xff, 0x4f]) {
        ffi::CODEC_FORMAT::OPJ_CODEC_J2K
    } else {
        ffi::CODEC_FORMAT::OPJ_CODEC_JP2
    };
    // SAFETY: every pointer comes from the library and is checked by it; the
    // components have as many samples as their size says.
    unsafe {
        let mut session = Session::new(ffi::opj_create_decompress(format), data.to_vec(), true);
        let mut parameters = MaybeUninit::zeroed();
        ffi::opj_set_default_decoder_parameters(parameters.as_mut_ptr());
        let status = ffi::opj_setup_decoder(session.codec, parameters.as_mut_ptr());
        session.check("setup", status)?;
        let status = ffi::opj_decoder_set_strict_mode(session.codec, 1);
        session.check("strict mode", status)?;
        let status = ffi::opj_read_header(session.stream, session.codec, &mut session.image);
        session.check("header", status)?;
        let status = ffi::opj_decode(session.codec, session.stream, session.image);
        session.check("image", status)?;
        let status = ffi::opj_end_decompress(session.codec, session.stream);
        session.check("end", status)?;

        let image = &*session.image;
        let components = std::slice::from_raw_parts(image.comps, image.numcomps as usize);
        let first = components.first().ok_or("no components")?;
        let mut planes = Planes {
            width: first.w,
            height: first.h,
            bit_depth: u8::try_from(first.prec).map_err(|e| e.to_string())?,
            components: Vec::new(),
            alpha: Vec::new(),
        };
        for component in components {
            let same = (component.w, component.h, component.prec) == (first.w, first.h, first.prec);
            if !same || component.sgnd != 0 || component.data.is_null() {
                return Err("components of different forms".into());
            }
            let count = component.w as usize * component.h as usize;
            let samples = std::slice::from_raw_parts(component.data, count);
            let samples: Result<Vec<u16>, _> = samples.iter().map(|&v| u16::try_from(v)).collect();
            planes.components.push(samples.map_err(|e| e.to_string())?);
            planes.alpha.push(component.alpha == 1);
        }
        let icc_profile = (!image.icc_profile_buf.is_null()).then(|| {
            let length = image.icc_profile_len as usize;
            std::slice::from_raw_parts(image.icc_profile_buf, length).to_vec()
        });
        Ok(Decoded {
            planes,
            icc_profile,
        })
    }
}

/// Decodes a JP2 file and applies its palette.
pub fn decode(file: &[u8]) -> Result<Image, String> {
    read_all(file)?.planes.into_image()
}

/// Decodes a codestream without container.
pub fn decode_codestream(data: &[u8]) -> Result<Planes, String> {
    Ok(read_all(data)?.planes.assume_alpha())
}

/// Encodes the channels of an image as they are, without losses and with one
/// thread.
pub fn encode(image: &Image, settings: &Settings) -> Result<Vec<u8>, String> {
    Prepared::new(image).encode(settings)
}

/// An image with a plane for each channel, as the library takes it.
pub struct Prepared {
    width: u32,
    height: u32,
    bit_depth: u32,
    planes: Vec<Vec<i32>>,
}

impl Prepared {
    #[must_use]
    pub fn new(image: &Image) -> Self {
        let channels = usize::from(image.layout.channels());
        let plane = |c: usize| match &image.samples {
            SampleBuf::U8(samples) => {
                let samples = samples.iter().skip(c).step_by(channels);
                samples.map(|&v| v.into()).collect()
            }
            SampleBuf::U16(samples) => {
                let samples = samples.iter().skip(c).step_by(channels);
                samples.map(|&v| v.into()).collect()
            }
        };
        Self {
            width: image.width,
            height: image.height,
            bit_depth: match &image.samples {
                SampleBuf::U8(_) => 8,
                SampleBuf::U16(_) => 16,
            },
            planes: (0..channels).map(plane).collect(),
        }
    }

    /// Like [`encode`]. The library takes the samples for itself, so it gets a
    /// copy of the planes.
    pub fn encode(&self, settings: &Settings) -> Result<Vec<u8>, String> {
        let channels = u32::try_from(self.planes.len()).map_err(|e| e.to_string())?;
        let format = if settings.container {
            ffi::CODEC_FORMAT::OPJ_CODEC_JP2
        } else {
            ffi::CODEC_FORMAT::OPJ_CODEC_J2K
        };
        let color = if channels < 3 {
            ffi::COLOR_SPACE::OPJ_CLRSPC_GRAY
        } else {
            ffi::COLOR_SPACE::OPJ_CLRSPC_SRGB
        };
        let side = |v: u32| c_int::try_from(v).map_err(|e| e.to_string());
        let smallest = self.width.min(self.height);
        let smallest = settings.tile.map_or(smallest, |tile| smallest.min(tile));
        let levels = u32::from(settings.levels).min(smallest.ilog2());
        // SAFETY: the structures are filled by the library before they are used,
        // and each component has as many samples as its size says.
        unsafe {
            let mut session = Session::new(ffi::opj_create_compress(format), Vec::new(), false);
            let mut component: ffi::opj_image_cmptparm_t = MaybeUninit::zeroed().assume_init();
            (component.dx, component.dy) = (1, 1);
            (component.w, component.h) = (self.width, self.height);
            (component.prec, component.bpp) = (self.bit_depth, self.bit_depth);
            let mut components = vec![component; channels as usize];
            session.image = ffi::opj_image_create(channels, components.as_mut_ptr(), color);
            let target = session.image.as_mut().ok_or("no memory")?;
            (target.x1, target.y1) = (self.width, self.height);
            for (c, plane) in self.planes.iter().enumerate() {
                let component = &mut *target.comps.add(c);
                component.alpha = u16::from(channels % 2 == 0 && c + 1 == self.planes.len());
                let count = self.width as usize * self.height as usize;
                let data = std::slice::from_raw_parts_mut(component.data, count);
                data.copy_from_slice(plane);
            }

            let mut parameters = MaybeUninit::zeroed();
            ffi::opj_set_default_encoder_parameters(parameters.as_mut_ptr());
            let mut parameters: ffi::opj_cparameters_t = parameters.assume_init();
            parameters.numresolution = side(levels + 1)?;
            parameters.cblockw_init = settings.block.0.into();
            parameters.cblockh_init = settings.block.1.into();
            parameters.mode = settings.bypass.into();
            parameters.tcp_mct = (settings.color_transform && channels > 2).into();
            parameters.tcp_numlayers = 1;
            parameters.cp_disto_alloc = 1;
            if let Some(tile) = settings.tile {
                parameters.tile_size_on = 1;
                (parameters.cp_tdx, parameters.cp_tdy) = (side(tile)?, side(tile)?);
            }
            let status = ffi::opj_setup_encoder(session.codec, &mut parameters, session.image);
            session.check("setup", status)?;
            let status = ffi::opj_start_compress(session.codec, session.image, session.stream);
            session.check("start", status)?;
            let status = ffi::opj_encode(session.codec, session.stream);
            session.check("image", status)?;
            let status = ffi::opj_end_compress(session.codec, session.stream);
            session.check("end", status)?;
            Ok(std::mem::take(&mut session.memory.data))
        }
    }
}

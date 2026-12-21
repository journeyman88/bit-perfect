// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! libwebp, the reference implementation of WebP.

use std::ffi::{CStr, c_int};
use std::mem::MaybeUninit;
use std::ptr;

use bit_perfect_core::ChannelLayout;
use libwebp_sys as ffi;

use crate::images::{Image, SampleBuf};

/// Decodes a file to RGBA. Data after the image is an error.
pub fn decode(file: &[u8]) -> Result<Image, String> {
    let declared = file
        .get(4..8)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or("the file is too short")?;
    if file.len() as u64 != u64::from(declared) + 8 {
        return Err("the size in the header is wrong".into());
    }
    let (mut width, mut height): (c_int, c_int) = (0, 0);
    // SAFETY: the pointer and the length describe `file`; the sizes are valid
    // places to write to.
    let data = unsafe { ffi::WebPDecodeRGBA(file.as_ptr(), file.len(), &mut width, &mut height) };
    if data.is_null() {
        return Err("libwebp cannot decode the file".into());
    }
    let size = |v: c_int| u32::try_from(v).map_err(|e| e.to_string());
    let (width, height) = (size(width)?, size(height)?);
    let length = width as usize * height as usize * 4;
    // SAFETY: after a success the data has four bytes for each pixel.
    let samples = unsafe { std::slice::from_raw_parts(data, length) }.to_vec();
    // SAFETY: it comes from libwebp and is not used any more.
    unsafe { ffi::WebPFree(data.cast()) };
    Ok(Image {
        width,
        height,
        layout: ChannelLayout::Rgba,
        samples: SampleBuf::U8(samples),
    })
}

/// Encodes an image that fits in 8 bits without losses, with one thread, at a
/// level from 0 to 9. The color of transparent pixels is kept.
pub fn encode(image: &Image, level: u8) -> Result<Vec<u8>, String> {
    Prepared::new(image)?.encode(level)
}

/// An image in the form that libwebp takes, so that a comparison of speed can
/// leave out the conversion.
pub struct Prepared {
    width: c_int,
    height: c_int,
    rgba: Vec<u8>,
}

impl Prepared {
    pub fn new(image: &Image) -> Result<Self, String> {
        if !image.fits_8_bits() {
            return Err("the image needs 16 bits".into());
        }
        let size = |v: u32| c_int::try_from(v).map_err(|e| e.to_string());
        Ok(Self {
            width: size(image.width)?,
            height: size(image.height)?,
            rgba: image
                .rgba16()
                .iter()
                .flatten()
                .map(|v| v.to_be_bytes()[0])
                .collect(),
        })
    }

    /// Like [`encode`].
    pub fn encode(&self, level: u8) -> Result<Vec<u8>, String> {
        let (width, height) = (self.width, self.height);
        let mut config = ffi::WebPConfig::new().map_err(|()| "wrong version of libwebp")?;
        // SAFETY: the configuration is initialized.
        if unsafe { ffi::WebPConfigLosslessPreset(&mut config, level.min(9).into()) } == 0 {
            return Err("invalid level".into());
        }
        config.exact = 1;

        let mut picture = ffi::WebPPicture::new().map_err(|()| "wrong version of libwebp")?;
        let mut writer = MaybeUninit::<ffi::WebPMemoryWriter>::uninit();
        // SAFETY: the function initializes the writer.
        let mut writer = unsafe {
            ffi::WebPMemoryWriterInit(writer.as_mut_ptr());
            writer.assume_init()
        };
        picture.use_argb = 1;
        (picture.width, picture.height) = (width, height);
        picture.writer = Some(ffi::WebPMemoryWrite);
        picture.custom_ptr = ptr::from_mut(&mut writer).cast();
        // SAFETY: `rgba` has every row of the picture, and the writer outlives
        // the calls. Both are freed once, after a copy of the result.
        unsafe {
            let imported =
                ffi::WebPPictureImportRGBA(&mut picture, self.rgba.as_ptr(), width * 4) != 0;
            let encoded = imported && ffi::WebPEncode(&config, &mut picture) != 0;
            let result = if encoded {
                Ok(std::slice::from_raw_parts(writer.mem, writer.size).to_vec())
            } else {
                Err(format!("libwebp cannot encode: {:?}", picture.error_code))
            };
            ffi::WebPPictureFree(&mut picture);
            ffi::WebPMemoryWriterClear(&mut writer);
            result
        }
    }
}

/// The content of a chunk of metadata, such as `ICCP`, as the muxer of
/// libwebp reads it.
pub fn chunk(file: &[u8], name: &CStr) -> Result<Option<Vec<u8>>, String> {
    assert_eq!(name.count_bytes(), 4, "a chunk has a name of four bytes");
    let data = ffi::WebPData {
        bytes: file.as_ptr(),
        size: file.len(),
    };
    // SAFETY: the data describes `file`, which is not copied and outlives the
    // muxer; the chunk found points into it.
    unsafe {
        let mux = ffi::WebPMuxCreateInternal(&data, 0, ffi::WebPGetMuxABIVersion());
        if mux.is_null() {
            return Err("libwebp cannot read the container".into());
        }
        let mut found = ffi::WebPData {
            bytes: ptr::null(),
            size: 0,
        };
        let status = ffi::WebPMuxGetChunk(mux, name.as_ptr(), &mut found);
        let result = match status {
            ffi::WebPMuxError::WEBP_MUX_OK if found.size == 0 => Ok(Some(Vec::new())),
            ffi::WebPMuxError::WEBP_MUX_OK => Ok(Some(
                std::slice::from_raw_parts(found.bytes, found.size).to_vec(),
            )),
            ffi::WebPMuxError::WEBP_MUX_NOT_FOUND => Ok(None),
            other => Err(format!("{other:?}")),
        };
        ffi::WebPMuxDelete(mux);
        result
    }
}

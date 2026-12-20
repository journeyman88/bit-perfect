// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Every format, used without knowing which it is.

#![cfg(all(
    feature = "jpeg2000",
    feature = "png",
    feature = "qoi",
    feature = "webp"
))]

use bit_perfect::jpeg2000::Jpeg2000Encoder;
use bit_perfect::png::PngEncoder;
use bit_perfect::qoi::QoiEncoder;
use bit_perfect::webp::WebpEncoder;
use bit_perfect::{
    ChannelLayout, EncodeOptions, ImageEncoder, ImageView, Metadata, Palette, Samples,
};

#[test]
fn encoders_are_interchangeable() {
    let palette = Palette::new([[1, 2, 3, 255], [4, 5, 6, 255]]).unwrap();
    let encoders: Vec<Box<dyn ImageEncoder>> = vec![
        Box::new(PngEncoder::new()),
        Box::new(WebpEncoder::new()),
        Box::new(Jpeg2000Encoder::new()),
        Box::new(QoiEncoder::new()),
        Box::new(PngEncoder::new().with_palette(palette.clone())),
        Box::new(WebpEncoder::new().with_palette(palette.clone())),
        Box::new(Jpeg2000Encoder::new().with_palette(palette)),
    ];
    let pixels = [1_u8, 2, 3, 4, 5, 6];
    let image = ImageView::new(2, 1, ChannelLayout::Rgb, Samples::U8(&pixels)).unwrap();
    let options = EncodeOptions::default();
    let mut names = Vec::new();
    for encoder in &encoders {
        let file = encoder.encode(image, &Metadata::default(), &options);
        let start = match encoder.format().name {
            "PNG" => &b"\x89PNG"[..],
            "QOI" => b"qoif",
            "WebP" => b"RIFF",
            "JPEG 2000" => b"\0\0\0\x0cjP  ",
            other => panic!("{other}"),
        };
        assert!(file.unwrap().starts_with(start));
        let payload = encoder.encode_payload(image, &options).unwrap();
        assert_eq!((payload.layout.width, payload.layout.height), (2, 1));
        names.push(encoder.format().name);
    }
    let all = ["PNG", "WebP", "JPEG 2000"];
    assert_eq!(names, [&all[..], &["QOI"], &all].concat());
}

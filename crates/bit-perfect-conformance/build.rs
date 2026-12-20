// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Compiles the functions in C that call libpng, and the reference
//! implementation of QOI.

fn main() {
    println!("cargo::rerun-if-changed=src/libpng.c");
    let includes = std::env::var_os("DEP_PNG_INCLUDE").expect("set by libpng-sys");
    cc::Build::new()
        .file("src/libpng.c")
        .includes(std::env::split_paths(&includes))
        .compile("bit_perfect_libpng");

    println!("cargo::rerun-if-changed=src/qoi.c");
    println!("cargo::rerun-if-changed=vendor/qoi/qoi.h");
    cc::Build::new()
        .file("src/qoi.c")
        .include("vendor/qoi")
        .compile("bit_perfect_qoi_reference");
}

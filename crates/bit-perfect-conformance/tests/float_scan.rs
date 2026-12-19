// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The check for floating point, on samples and on the published crates.

use std::fs;

use bit_perfect_conformance::{float_scan, workspace};

fn tokens(source: &str) -> Vec<String> {
    let findings = float_scan::scan(source).expect("valid tokens");
    findings.into_iter().map(|f| f.token).collect()
}

#[test]
fn finds_floating_point() {
    for (source, expected) in [
        ("fn f(x: f32) {}", "f32"),
        ("type T = Vec<[f64; 2]>;", "f64"),
        ("let a = 1.5;", "1.5"),
        ("let a = 1.;", "1."),
        ("let a = 1e3;", "1e3"),
        ("let a = 2E-3;", "2E-3"),
        ("let a = 1f32;", "1f32"),
        ("let a = 2.0_f64.log2();", "2.0_f64"),
        ("let a = ..1.5;", "1.5"),
        ("let a = 0..=1.5;", "1.5"),
        ("m!{ [ ( 1.5 ) ] }", "1.5"),
    ] {
        assert_eq!(tokens(source), [expected], "{source}");
    }
}

#[test]
fn accepts_everything_else() {
    for source in [
        "let a = 15 + 1_000u64 + 1usize + 2_isize;",
        "let a = 0x1f32 + 0x1e3 + 0b10 + 0o17;",
        "let a = 0..10; let b = 0..=10; let c = ..5;",
        "let a = x.0; let b = x.0.1; let c = x.0.1.2; let d = f(x).0.1;",
        "// 1.5 f32\n/* f64 */ let a = 1;",
        "/// Not 1.5, nor f32.\nfn f() {}",
        r##"let a = "1.5 f32"; let b = r#"f64"#; let c = b"1e3"; let d = 'e';"##,
        "let f32x = my_f64;",
    ] {
        assert_eq!(tokens(source), [""; 0], "{source}");
    }
}

#[test]
fn reports_the_line() {
    let findings = float_scan::scan("fn f() {\n    let a = 1;\n    g(1.5);\n}").unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 3);
}

#[test]
fn published_crates_have_no_floating_point() {
    let mut problems = Vec::new();
    let mut scanned = 0;
    for dir in workspace::crate_dirs() {
        if dir.ends_with("bit-perfect-conformance") {
            continue;
        }
        for file in workspace::rust_files(&dir.join("src")) {
            let source = fs::read_to_string(&file).unwrap();
            let findings =
                float_scan::scan(&source).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            scanned += 1;
            for f in findings {
                problems.push(format!("{}:{}: {}", file.display(), f.line, f.token));
            }
        }
    }
    assert!(scanned >= 2, "the sources were not found");
    assert!(
        problems.is_empty(),
        "floating point in library code:\n{}",
        problems.join("\n")
    );
}

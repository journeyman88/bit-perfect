// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The Clippy configuration rejects the code it is meant to reject.
//!
//! Ignored by default, because it needs Clippy on the machine that runs it:
//! `cargo test -p bit-perfect-conformance --test lints -- --ignored`.

use std::fs;
use std::path::Path;
use std::process::Command;

use bit_perfect_conformance::workspace;
use serde_json::Value as Json;
use toml::{Table, Value};

/// A lint and a function it must reject.
const SAMPLES: [(&str, &str); 17] = [
    (
        "disallowed_types",
        "fn s(n: u32) -> u32 { (n as f32) as u32 }",
    ),
    (
        "disallowed_types",
        "fn s(n: u32) -> u32 { f64::from(n).sqrt() as u32 }",
    ),
    (
        "float_arithmetic",
        "fn s(n: u32) -> bool { let x = 1.5; let y = x * 2.0; n > y as u32 }",
    ),
    (
        "default_numeric_fallback",
        "fn s() -> u32 { let a = 1.5; a as u32 }",
    ),
    (
        "default_numeric_fallback",
        "fn s() -> bool { let x = 7; x > 3 }",
    ),
    (
        "cast_possible_truncation",
        "fn s(n: u64) -> usize { n as usize }",
    ),
    (
        "cast_possible_truncation",
        "fn s(n: usize) -> u32 { n as u32 }",
    ),
    ("cast_possible_wrap", "fn s(n: u32) -> i32 { n as i32 }"),
    ("cast_sign_loss", "fn s(n: i32) -> u32 { n as u32 }"),
    ("disallowed_types", "fn s(n: isize) -> bool { n > 0 }"),
    (
        "host_endian_bytes",
        "fn s(n: u32) -> [u8; 4] { n.to_ne_bytes() }",
    ),
    (
        "host_endian_bytes",
        "fn s(b: [u8; 4]) -> u32 { u32::from_ne_bytes(b) }",
    ),
    (
        "disallowed_types",
        "fn s() -> usize { std::collections::HashMap::<u8, u8>::new().len() }",
    ),
    (
        "disallowed_types",
        "fn s() -> usize { std::collections::HashSet::<u8>::new().len() }",
    ),
    (
        "disallowed_types",
        "fn s() { let _ = std::time::Instant::now(); }",
    ),
    (
        "disallowed_types",
        "fn s() { let _ = std::time::SystemTime::now(); }",
    ),
    (
        "disallowed_methods",
        "fn s() -> bool { std::thread::available_parallelism().is_ok() }",
    ),
];

/// Code that must be accepted.
const ACCEPTED: [&str; 2] = [
    "fn s(v: &[u8], i: u32) -> u8 { v[i as usize] }",
    "fn s(n: u32) -> [u8; 4] { n.wrapping_mul(0x9E37_79B1).to_le_bytes() }",
];

/// Runs Clippy on a package made of `samples`, one per line, with the
/// configuration of the workspace. Returns the lines (from 1) and names of
/// the lints that fired.
fn run_clippy(dir: &Path, samples: &[&str]) -> Vec<(usize, String)> {
    let root = workspace::root();
    let manifest: Table = fs::read_to_string(root.join("Cargo.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let mut package = Table::new();
    package.insert("name".into(), "lint-samples".into());
    package.insert("edition".into(), "2024".into());
    let mut sample_manifest = Table::new();
    sample_manifest.insert("package".into(), Value::Table(package));
    sample_manifest.insert("lints".into(), manifest["workspace"]["lints"].clone());
    // Its own workspace, not a member of ours.
    sample_manifest.insert("workspace".into(), Value::Table(Table::new()));

    let source: String = samples
        .iter()
        .enumerate()
        .map(|(i, sample)| {
            format!(
                "pub {}\n",
                sample.replacen("fn s(", &format!("fn s{i}("), 1)
            )
        })
        .collect();

    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("Cargo.toml"), sample_manifest.to_string()).unwrap();
    fs::write(dir.join("src/lib.rs"), source).unwrap();
    fs::copy(root.join("clippy.toml"), dir.join("clippy.toml")).unwrap();

    let output = Command::new(env!("CARGO"))
        .args(["clippy", "--offline", "--message-format=json"])
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output()
        .expect("cargo runs");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let messages: Vec<Json> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        messages.iter().any(|m| m["reason"] == "build-finished"),
        "Clippy did not run:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    messages
        .iter()
        .filter(|m| m["reason"] == "compiler-message" && m["message"]["level"] == "error")
        .filter_map(|m| {
            let lint = m["message"]["code"]["code"].as_str()?;
            let line = m["message"]["spans"][0]["line_start"].as_u64()?;
            Some((usize::try_from(line).unwrap(), lint.to_owned()))
        })
        .collect()
}

#[test]
#[ignore = "needs Clippy"]
fn clippy_rejects_the_samples() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lint-samples");
    let rejected = SAMPLES.iter().map(|(_, sample)| *sample);
    let samples: Vec<&str> = rejected.chain(ACCEPTED).collect();
    let errors = run_clippy(&dir, &samples);

    for (i, (lint, sample)) in SAMPLES.iter().enumerate() {
        let expected = (i + 1, format!("clippy::{lint}"));
        assert!(errors.contains(&expected), "{lint} missed: {sample}");
    }
    for (line, lint) in &errors {
        assert!(*line <= SAMPLES.len(), "{lint}: {}", samples[line - 1]);
    }
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Golden files: one line per case, with the hashes of what it gives.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

/// The variable that asks to rewrite the golden files, when set to `1`.
pub const UPDATE_VARIABLE: &str = "UPDATE_GOLDEN";

/// The name of each case and its value.
pub type Entries = BTreeMap<String, String>;

/// True if the golden files must be rewritten instead of checked.
pub fn update_requested() -> bool {
    std::env::var(UPDATE_VARIABLE).is_ok_and(|v| v == "1")
}

/// Length and SHA-256 of `data`, for an entry.
pub fn fingerprint(data: &[u8]) -> String {
    let mut text = format!("{}:", data.len());
    for byte in Sha256::digest(data) {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// Compares `entries` with the golden file at `path` and returns the
/// differences. With `update`, writes the file instead; otherwise it is never
/// written.
pub fn check(path: &Path, entries: &Entries, update: bool) -> Vec<String> {
    if update {
        let text: String = entries
            .iter()
            .map(|(name, value)| format!("{name} {value}\n"))
            .collect();
        fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        return Vec::new();
    }
    // A missing file is like an empty one: every case is missing.
    let text = fs::read_to_string(path).unwrap_or_default();
    let recorded: BTreeMap<&str, &str> = text
        .lines()
        .filter_map(|line| line.split_once(' '))
        .collect();
    let mut failures = Vec::new();
    for (name, value) in entries {
        match recorded.get(name.as_str()) {
            None => failures.push(format!("{name}: no golden hash")),
            Some(golden) if golden != value => {
                failures.push(format!("{name}: the output changed: {value}, was {golden}"));
            }
            Some(_) => {}
        }
    }
    for name in recorded.keys() {
        if !entries.contains_key(*name) {
            failures.push(format!("{name}: golden hash of a case that does not exist"));
        }
    }
    failures
}

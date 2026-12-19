// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The manifests keep the published crates at one exact version and under
//! the lints of the workspace.

use std::fs;
use std::path::Path;

use bit_perfect_conformance::workspace;
use toml::{Table, Value};

fn manifest(dir: &Path) -> Table {
    let path = dir.join("Cargo.toml");
    let text = fs::read_to_string(&path).unwrap();
    text.parse()
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn inherits(value: Option<&Value>) -> bool {
    value
        .and_then(|v| v.get("workspace"))
        .and_then(Value::as_bool)
        == Some(true)
}

/// Directory name and manifest of every crate that can be published.
fn published() -> Vec<(String, Table)> {
    let crates: Vec<(String, Table)> = workspace::crate_dirs()
        .into_iter()
        .map(|dir| {
            let name = dir.file_name().unwrap().to_str().unwrap().to_owned();
            (name, manifest(&dir))
        })
        .filter(|(_, m)| m["package"].get("publish").and_then(Value::as_bool) != Some(false))
        .collect();
    assert!(crates.len() >= 2, "the crates were not found");
    crates
}

#[test]
fn published_crates_share_version_and_lints() {
    for (name, m) in published() {
        assert_eq!(m["package"]["name"].as_str(), Some(name.as_str()));
        assert!(inherits(m["package"].get("version")), "{name}: version");
        assert!(inherits(m.get("lints")), "{name}: lints");
    }
}

#[test]
fn internal_dependencies_are_exact() {
    let root = manifest(&workspace::root());
    let version = root["workspace"]["package"]["version"].as_str().unwrap();
    let exact = format!("={version}");
    let shared = root["workspace"]["dependencies"].as_table().unwrap();

    let crates = published();
    let names: Vec<&str> = crates.iter().map(|(name, _)| name.as_str()).collect();

    for (name, dependency) in shared {
        if names.contains(&name.as_str()) {
            assert_eq!(
                dependency.get("version").and_then(Value::as_str),
                Some(exact.as_str()),
                "{name} in [workspace.dependencies]"
            );
        }
    }
    for (krate, m) in &crates {
        let Some(dependencies) = m.get("dependencies").and_then(Value::as_table) else {
            continue;
        };
        for (name, dependency) in dependencies {
            if names.contains(&name.as_str()) {
                assert!(
                    inherits(Some(dependency)),
                    "{krate}: {name} must be inherited from the workspace"
                );
            }
        }
    }
}

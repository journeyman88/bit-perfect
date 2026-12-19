// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! Finds floating point in Rust sources.
//!
//! It completes the Clippy lints, which miss literals used without
//! arithmetic, such as `2.0_f64.log2()`. It works on tokens, so comments and
//! strings never match, and needs no type information.

use std::str::FromStr;

use proc_macro2::{LexError, Spacing, TokenStream, TokenTree};

/// A floating-point type name or literal found in a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Line of the token, counted from 1.
    pub line: usize,
    /// The token as written.
    pub token: String,
}

/// Every `f32`, `f64` and floating-point literal in `source`, in order.
/// Fails if `source` cannot be split into Rust tokens.
pub fn scan(source: &str) -> Result<Vec<Finding>, LexError> {
    let mut findings = Vec::new();
    scan_stream(TokenStream::from_str(source)?, &mut findings);
    Ok(findings)
}

fn scan_stream(stream: TokenStream, findings: &mut Vec<Finding>) {
    // In `x.0.1` the lexer reads `0.1` as one literal. It is a field access
    // when the dot before it is not the end of a range (`..0.1`).
    let mut after_field_dot = false;
    let mut after_joint_dot = false;
    for tree in stream {
        let line = tree.span().start().line;
        let mut field_dot = false;
        let mut joint_dot = false;
        let found = match &tree {
            TokenTree::Group(group) => {
                scan_stream(group.stream(), findings);
                false
            }
            TokenTree::Ident(ident) => ident == "f32" || ident == "f64",
            TokenTree::Literal(literal) => !after_field_dot && is_float(&literal.to_string()),
            TokenTree::Punct(punct) => {
                if punct.as_char() == '.' {
                    joint_dot = punct.spacing() == Spacing::Joint;
                    field_dot = !joint_dot && !after_joint_dot;
                }
                false
            }
        };
        if found {
            findings.push(Finding {
                line,
                token: tree.to_string(),
            });
        }
        after_field_dot = field_dot;
        after_joint_dot = joint_dot;
    }
}

/// True if `literal`, as written in the source, is a floating-point number.
fn is_float(literal: &str) -> bool {
    const INTEGER_SUFFIXES: [&str; 12] = [
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
    ];
    literal.starts_with(|c: char| c.is_ascii_digit())
        && !["0x", "0o", "0b"].iter().any(|p| literal.starts_with(p))
        && !INTEGER_SUFFIXES.iter().any(|s| literal.ends_with(s))
        && literal.contains(['.', 'e', 'E', 'f'])
}

// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

//! The only code of the library that hands work to other threads.

use rayon::prelude::*;

/// Applies `f` to every item and returns the results in the order of the
/// items, whichever finishes first.
///
/// With `single_thread` everything runs on the calling thread. Otherwise the
/// work goes to the current `rayon` pool.
pub fn map<T: Sync, R: Send>(
    items: &[T],
    single_thread: bool,
    f: impl Fn(&T) -> R + Sync + Send,
) -> Vec<R> {
    if single_thread || items.len() < 2 {
        items.iter().map(f).collect()
    } else {
        items.par_iter().map(f).collect()
    }
}

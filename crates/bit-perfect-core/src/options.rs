// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 The bit-perfect Authors

use crate::InputError;

/// How much work the encoder may do, from 0 (fastest) to 9 (most thorough).
///
/// Each level is an amount of work, never of time, so the output does not
/// depend on the speed of the machine. A higher level usually gives a smaller
/// file, but not for every image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effort(u8);

impl Effort {
    pub const MIN: Self = Self(0);
    pub const MAX: Self = Self(9);

    /// # Errors
    ///
    /// If `level` is greater than 9.
    pub const fn new(level: u8) -> Result<Self, InputError> {
        if level > Self::MAX.0 {
            return Err(InputError::EffortOutOfRange { level });
        }
        Ok(Self(level))
    }

    /// The level, from 0 to 9.
    #[must_use]
    pub const fn level(self) -> u8 {
        self.0
    }
}

/// 5.
impl Default for Effort {
    fn default() -> Self {
        Self(5)
    }
}

/// The kind of image to optimize for.
///
/// It affects only size and speed: every preset accepts every image, and is
/// lossless.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Preset {
    /// No assumption.
    #[default]
    Generic,
    /// Photographs.
    Photo,
    /// Digital paintings.
    Picture,
    /// Flat graphics, such as icons, diagrams and screenshots.
    Graphics,
}

/// The options that have meaning for every format.
///
/// Settings that only some formats have, such as a palette, belong to the
/// encoder of the format.
///
/// ```
/// use bit_perfect_core::{Effort, EncodeOptions, Preset};
///
/// let options = EncodeOptions::default()
///     .with_effort(Effort::MAX)
///     .with_preset(Preset::Graphics);
/// assert!(!options.single_thread);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EncodeOptions {
    /// Default: 5.
    pub effort: Effort,
    /// Default: [`Preset::Generic`].
    pub preset: Preset,
    /// Use only the calling thread. It never changes the output, only the
    /// speed. Default: false.
    pub single_thread: bool,
}

impl EncodeOptions {
    #[must_use]
    pub const fn with_effort(mut self, effort: Effort) -> Self {
        self.effort = effort;
        self
    }

    #[must_use]
    pub const fn with_preset(mut self, preset: Preset) -> Self {
        self.preset = preset;
        self
    }

    #[must_use]
    pub const fn with_single_thread(mut self, single_thread: bool) -> Self {
        self.single_thread = single_thread;
        self
    }
}

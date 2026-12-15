//! What the web page may change, and the bounds it is held to.

use serde::{Deserialize, Serialize};

use crate::MAX_HALF_TURNS;

/// How the spiral runs. Every field is checked by [`Settings::validate`] before the firmware
/// takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Turns from the rim to the centre, and as many back out.
    pub half_turns: u32,
    /// Milliseconds per step: 256 steps make a turn.
    pub step_ms: u32,
    /// Out of 255; 0 is dark.
    pub brightness: u8,
    /// Holds the spiral where it stands; the LED stays lit.
    pub paused: bool,
}

/// Why [`Settings::validate`] refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsError {
    HalfTurns,
    StepMs,
}

impl SettingsError {
    /// The reason, for the HTTP response.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::HalfTurns => "half_turns must be 1..=16",
            Self::StepMs => "step_ms must be 5..=1000",
        }
    }
}

impl Settings {
    /// The fastest step: below this the LED's own write and the log outrun it.
    pub const MIN_STEP_MS: u32 = 5;
    /// The slowest: a turn then takes over four minutes.
    pub const MAX_STEP_MS: u32 = 1000;

    /// What the firmware starts with.
    pub const DEFAULT: Self = Self {
        half_turns: 3,
        step_ms: 60,
        brightness: 24,
        paused: false,
    };

    /// These settings, if every field is in bounds.
    ///
    /// # Errors
    ///
    /// The first field out of bounds.
    pub const fn validate(self) -> Result<Self, SettingsError> {
        if self.half_turns < 1 || self.half_turns > MAX_HALF_TURNS {
            return Err(SettingsError::HalfTurns);
        }
        if self.step_ms < Self::MIN_STEP_MS || self.step_ms > Self::MAX_STEP_MS {
            return Err(SettingsError::StepMs);
        }
        Ok(self)
    }
}

const _: () = assert!(Settings::DEFAULT.validate().is_ok());
const _: () = assert!(
    MAX_HALF_TURNS == 16,
    "SettingsError::message names the bound"
);

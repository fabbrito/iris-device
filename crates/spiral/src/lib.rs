//! The HSV-disk spiral: where the colour stands at each step of the cycle.
//!
//! Hue is the disk's angle, saturation its radius. The cycle starts on the rim, turns inward to
//! the white centre over `half_turns` turns, then back out over as many, and wraps.
//!
//! No hardware here: the firmware shows the colour, the host tests prove the path. The
//! [`Settings`] the web page sends are checked here too.

#![no_std]

mod settings;

pub use settings::{Settings, SettingsError};
pub use smart_leds::hsv::Hsv;

/// One turn is every hue `Hsv` can name.
pub const TURN_STEPS: u32 = 256;
/// The most turns from rim to centre: past this the saturation steps are too fine to see.
pub const MAX_HALF_TURNS: u32 = 16;

const _: () = assert!(TURN_STEPS == u8::MAX as u32 + 1);

/// A point the cycle passes once per cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Full saturation, heading inward.
    Rim,
    /// White, heading outward.
    Centre,
}

#[derive(Clone, Copy, Debug)]
pub struct Spiral {
    half_turns: u32,
    step: u32,
}

impl Spiral {
    /// A spiral on the rim, `half_turns` turns from the centre.
    ///
    /// # Panics
    ///
    /// When `half_turns` is outside `1..=MAX_HALF_TURNS`: a caller's mistake, never input.
    #[must_use]
    pub fn new(half_turns: u32) -> Self {
        assert!(
            (1..=MAX_HALF_TURNS).contains(&half_turns),
            "half_turns out of 1..={MAX_HALF_TURNS}"
        );
        Self {
            half_turns,
            step: 0,
        }
    }

    #[must_use]
    pub const fn half_turns(&self) -> u32 {
        self.half_turns
    }

    #[must_use]
    pub const fn step(&self) -> u32 {
        self.step
    }

    /// Steps from the rim to the centre.
    #[must_use]
    pub const fn half_steps(&self) -> u32 {
        self.half_turns * TURN_STEPS
    }

    /// Steps from the rim, to the centre, and back.
    #[must_use]
    pub const fn cycle_steps(&self) -> u32 {
        2 * self.half_steps()
    }

    /// The colour at the current step: hue the angle, saturation the radius.
    ///
    /// # Panics
    ///
    /// Never from outside: `advance` keeps the step inside the cycle, and the asserts hold it.
    #[must_use]
    pub fn color(&self) -> Hsv {
        assert!(self.step < self.cycle_steps());
        // Rim at both ends of the cycle, centre halfway.
        let radius_steps = self.step.abs_diff(self.half_steps());
        assert!(radius_steps <= self.half_steps());
        Hsv {
            hue: (self.step % TURN_STEPS) as u8,
            sat: (radius_steps * u32::from(u8::MAX) / self.half_steps()) as u8,
            val: u8::MAX,
        }
    }

    /// The mark the current step stands on, if any.
    #[must_use]
    pub fn mark(&self) -> Option<Mark> {
        if self.step == 0 {
            Some(Mark::Rim)
        } else if self.step == self.half_steps() {
            Some(Mark::Centre)
        } else {
            None
        }
    }

    /// One step along; the last step wraps to the rim.
    pub fn advance(&mut self) {
        self.step = (self.step + 1) % self.cycle_steps();
    }

    /// Re-spaces the spiral to `half_turns`, keeping the hue and, within half a turn, the share
    /// of the cycle walked: the LED does not jump. The cycle is a loop - its end is its start -
    /// so the nearest step may wrap.
    ///
    /// # Panics
    ///
    /// When `half_turns` is outside `1..=MAX_HALF_TURNS`, as [`Spiral::new`].
    pub fn set_half_turns(&mut self, half_turns: u32) {
        let mut next = Self::new(half_turns);
        let hue = i64::from(self.step % TURN_STEPS);
        let (from, to) = (i64::from(self.half_turns), i64::from(half_turns));
        let turn = i64::from(TURN_STEPS);
        // The same share of the new cycle is step * to / from; the nearest step with this hue is
        // a whole number of turns from the hue, rounded - all scaled by `from` to stay integer.
        let scaled = i64::from(self.step) * to - hue * from;
        let turns = (scaled + turn / 2 * from)
            .div_euclid(turn * from)
            .rem_euclid(2 * to);
        next.step = (turns * turn + hue) as u32;
        assert!(next.step < next.cycle_steps());
        *self = next;
    }
}

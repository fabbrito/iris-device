//! The HSV-disk spiral: where the colour stands at each step of the cycle.
//!
//! Hue is the disk's angle, saturation its radius. The cycle starts on the rim, turns inward to
//! the white centre over `half_turns` turns, then back out over as many, and wraps.
//!
//! No hardware here: the firmware shows the colour, the host tests prove the path.

#![no_std]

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
}

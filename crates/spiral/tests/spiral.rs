//! The spiral's path, step by step, for every `half_turns` it accepts.

use spiral::{MAX_HALF_TURNS, Mark, Spiral, TURN_STEPS};

/// Every colour of one cycle, in order.
fn cycle(half_turns: u32) -> Vec<spiral::Hsv> {
    let mut spiral = Spiral::new(half_turns);
    (0..spiral.cycle_steps())
        .map(|_| {
            let color = spiral.color();
            spiral.advance();
            color
        })
        .collect()
}

#[test]
fn starts_on_the_rim_in_red() {
    let color = Spiral::new(3).color();
    assert_eq!((color.hue, color.sat, color.val), (0, u8::MAX, u8::MAX));
}

#[test]
fn is_white_halfway() {
    for half_turns in 1..=MAX_HALF_TURNS {
        let mut spiral = Spiral::new(half_turns);
        for _ in 0..spiral.half_steps() {
            spiral.advance();
        }
        assert_eq!(spiral.color().sat, 0, "half_turns {half_turns}");
        assert_eq!(spiral.mark(), Some(Mark::Centre));
    }
}

#[test]
fn closes_inward_then_opens_outward() {
    for half_turns in 1..=MAX_HALF_TURNS {
        let colors = cycle(half_turns);
        let half = (half_turns * TURN_STEPS) as usize;
        let (inward, outward) = colors.split_at(half);
        assert!(
            inward.windows(2).all(|w| w[1].sat <= w[0].sat),
            "half_turns {half_turns}"
        );
        assert!(
            outward.windows(2).all(|w| w[1].sat >= w[0].sat),
            "half_turns {half_turns}"
        );
    }
}

#[test]
fn hue_turns_one_step_at_a_time_across_the_wrap() {
    for half_turns in 1..=MAX_HALF_TURNS {
        let colors = cycle(half_turns);
        let wrapped = colors.iter().chain(colors.first());
        let hues: Vec<u8> = wrapped.map(|c| c.hue).collect();
        assert!(
            hues.windows(2).all(|w| w[1] == w[0].wrapping_add(1)),
            "half_turns {half_turns}"
        );
    }
}

#[test]
fn wraps_back_to_the_rim() {
    let mut spiral = Spiral::new(2);
    for _ in 0..spiral.cycle_steps() {
        spiral.advance();
    }
    assert_eq!(spiral.step(), 0);
    assert_eq!(spiral.mark(), Some(Mark::Rim));
}

#[test]
fn marks_only_rim_and_centre_once_each() {
    let mut spiral = Spiral::new(3);
    let mut marks = Vec::new();
    for _ in 0..spiral.cycle_steps() {
        marks.extend(spiral.mark());
        spiral.advance();
    }
    assert_eq!(marks, [Mark::Rim, Mark::Centre]);
}

#[test]
#[should_panic(expected = "half_turns out of")]
fn rejects_no_turns() {
    let _ = Spiral::new(0);
}

#[test]
#[should_panic(expected = "half_turns out of")]
fn rejects_too_many_turns() {
    let _ = Spiral::new(MAX_HALF_TURNS + 1);
}

#[test]
fn respacing_keeps_the_hue_and_the_share_walked() {
    for from in 1..=MAX_HALF_TURNS {
        for to in 1..=MAX_HALF_TURNS {
            let mut spiral = Spiral::new(from);
            for step in 0..spiral.cycle_steps() {
                let (hue, share) = (
                    spiral.color().hue,
                    f64::from(step) / f64::from(spiral.cycle_steps()),
                );
                let mut respaced = spiral;
                respaced.set_half_turns(to);
                assert_eq!(respaced.half_turns(), to);
                assert_eq!(respaced.color().hue, hue, "{from} -> {to} at {step}");
                let respaced_share = f64::from(respaced.step()) / f64::from(respaced.cycle_steps());
                // At most half a turn of the new cycle off, measured around the loop.
                let half_turn = f64::from(TURN_STEPS / 2) / f64::from(respaced.cycle_steps());
                let off = (respaced_share - share).abs();
                let off = off.min(1.0 - off);
                assert!(
                    off <= half_turn + 1e-9,
                    "{from} -> {to} at {step}: off {off}"
                );
                spiral.advance();
            }
        }
    }
}

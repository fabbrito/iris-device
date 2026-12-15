//! The bounds the web page's settings are held to.

use spiral::{MAX_HALF_TURNS, Settings, SettingsError};

#[test]
fn default_is_valid() {
    assert_eq!(Settings::DEFAULT.validate(), Ok(Settings::DEFAULT));
}

#[test]
fn half_turns_bounds() {
    for (half_turns, valid) in [
        (0, false),
        (1, true),
        (MAX_HALF_TURNS, true),
        (MAX_HALF_TURNS + 1, false),
    ] {
        let settings = Settings {
            half_turns,
            ..Settings::DEFAULT
        };
        let expected = if valid {
            Ok(settings)
        } else {
            Err(SettingsError::HalfTurns)
        };
        assert_eq!(settings.validate(), expected, "half_turns {half_turns}");
    }
}

#[test]
fn step_ms_bounds() {
    let (min, max) = (Settings::MIN_STEP_MS, Settings::MAX_STEP_MS);
    for (step_ms, valid) in [(min - 1, false), (min, true), (max, true), (max + 1, false)] {
        let settings = Settings {
            step_ms,
            ..Settings::DEFAULT
        };
        let expected = if valid {
            Ok(settings)
        } else {
            Err(SettingsError::StepMs)
        };
        assert_eq!(settings.validate(), expected, "step_ms {step_ms}");
    }
}

#[test]
fn every_brightness_and_pause_is_valid() {
    for brightness in 0..=u8::MAX {
        for paused in [false, true] {
            let settings = Settings {
                brightness,
                paused,
                ..Settings::DEFAULT
            };
            assert!(settings.validate().is_ok());
        }
    }
}

#[test]
fn reads_the_page_json() {
    let json = r#"{"half_turns":5,"step_ms":30,"brightness":100,"paused":true}"#;
    let settings: Settings = serde_json::from_str(json).unwrap();
    assert_eq!(
        settings,
        Settings {
            half_turns: 5,
            step_ms: 30,
            brightness: 100,
            paused: true
        }
    );
}

//! Bakes the Wi-Fi credentials into the firmware: `WIFI_SSID` and `WIFI_PASSWORD` from the
//! environment, else from the repo's `.env` (git-ignored). Neither is ever printed: a malformed
//! `.env` is reported by line kind, never by content. Without both, the firmware builds without
//! Wi-Fi.

use std::{env, path::PathBuf};

const KEYS: [&str; 2] = ["WIFI_SSID", "WIFI_PASSWORD"];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let env_file = manifest_dir.join("../../.env");
    println!("cargo::rerun-if-changed={}", env_file.display());
    for key in KEYS {
        println!("cargo::rerun-if-env-changed={key}");
    }

    let mut from_file = Vec::new();
    if let Ok(lines) = dotenvy::from_path_iter(&env_file) {
        for line in lines {
            match line {
                Ok(pair) => from_file.push(pair),
                Err(_) => println!("cargo::warning=.env: a line dotenvy cannot parse, skipped"),
            }
        }
    }

    for key in KEYS {
        let value = env::var(key).ok().or_else(|| {
            from_file
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
        });
        if let Some(value) = value {
            println!("cargo::rustc-env={key}={value}");
        }
    }
}

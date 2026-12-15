//! Where the spiral and the web meet: the page writes settings, the spiral publishes where it
//! stands - kept for `GET /state`, and pushed to every live page's WebSocket. One lock, held only to
//! copy in or out.

use core::cell::Cell;

use embassy_sync::{
    blocking_mutex::{Mutex, raw::CriticalSectionRawMutex},
    watch::{Receiver, Watch},
};
use serde::Serialize;
use spiral::Settings;

/// Pages watching live at once: one receiver each. Fewer than the web tasks, so the page itself
/// and settings always find a free one.
pub const LIVE_PAGES: usize = 4;

/// What `GET /state` answers: the settings in force and the spiral's last step.
#[derive(Clone, Copy, Serialize)]
pub struct Snapshot {
    pub settings: Settings,
    pub step: u32,
    pub cycle_steps: u32,
    pub hue: u8,
    pub sat: u8,
    /// The colour before gamma and brightness: what the LED is meant to look like.
    pub rgb: [u8; 3],
}

/// The settings the page last sent, and where the spiral stood at its last step.
#[derive(Clone, Copy)]
struct Shared {
    settings: Settings,
    snapshot: Snapshot,
}

static SHARED: Mutex<CriticalSectionRawMutex, Cell<Shared>> = Mutex::new(Cell::new(Shared {
    settings: Settings::DEFAULT,
    snapshot: Snapshot {
        settings: Settings::DEFAULT,
        step: 0,
        cycle_steps: 0,
        hue: 0,
        sat: 0,
        rgb: [0; 3],
    },
}));

/// The latest snapshot for the live pages; a slow page skips to the newest, never queues.
static LIVE: Watch<CriticalSectionRawMutex, Snapshot, LIVE_PAGES> = Watch::new();

/// The settings the spiral runs with next. Already validated: only [`set_settings`] writes them.
pub fn settings() -> Settings {
    SHARED.lock(|shared| shared.get().settings)
}

/// Takes settings the page sent, once `Settings::validate` passed them.
pub fn set_settings(settings: Settings) {
    SHARED.lock(|shared| {
        shared.set(Shared {
            settings,
            ..shared.get()
        });
    });
}

pub fn snapshot() -> Snapshot {
    SHARED.lock(|shared| shared.get().snapshot)
}

pub fn publish(snapshot: Snapshot) {
    SHARED.lock(|shared| {
        shared.set(Shared {
            snapshot,
            ..shared.get()
        });
    });
    LIVE.sender().send(snapshot);
}

/// A live page's feed of snapshots; `None` when [`LIVE_PAGES`] are already watching. Dropping it
/// frees the slot.
pub fn watch() -> Option<Receiver<'static, CriticalSectionRawMutex, Snapshot, LIVE_PAGES>> {
    LIVE.receiver()
}

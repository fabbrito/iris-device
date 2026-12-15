//! HSV-disk spiral on the ESP32-C6 devkit's RGB LED (WS2812 on GPIO8), on the home Wi-Fi, with a
//! page to watch and steer it.
//!
//! Hue is the disk's angle, saturation its radius: the colour circles while it closes on the white
//! centre, then opens back out to the rim, and loops (`crates/spiral`).
//!
//! `main` brings the chip up and hands each job to its module, as Embassy tasks:
//! - [`led`] — the spiral on the LED, and its console log;
//! - [`wifi`] — the station, kept joined, and the IP stack;
//! - [`web`] — the page, the state, the settings;
//! - [`mdns`] — the board's name on the LAN, `rainbow.local`;
//! - [`shared`] — where the spiral and the web meet.

#![no_std]
#![no_main]

mod led;
mod mdns;
mod shared;
mod web;
mod wifi;

use embassy_executor::{SpawnError, SpawnToken, Spawner};
use embassy_time::{Duration, Timer};
use esp_alloc as _;
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, ram, timer::timg::TimerGroup};
use esp_println::println;

esp_bootloader_esp_idf::esp_app_desc!();

/// The radio's heap beside the reclaimed bootloader RAM: esp-hal's DHCP example's size.
const HEAP_BYTES: usize = 36 * 1024;

#[esp_hal::main]
async fn main(spawner: Spawner) -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    println!("esp32-c6-rainbow: starting");

    esp_alloc::heap_allocator!(#[ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);
    esp_alloc::heap_allocator!(size: HEAP_BYTES);
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    let led = led::init(peripherals.RMT, peripherals.RMT_CH0, peripherals.GPIO8);
    spawn(spawner, led::spiral_task(led), "spiral");

    let Some(stack) = wifi::start(spawner, peripherals.WIFI) else {
        println!("wifi: no credentials built in (.env), LED only");
        park().await
    };
    web::start(spawner, stack);
    mdns::start(spawner, stack);

    stack.wait_config_up().await;
    if let Some(config) = stack.config_v4() {
        println!(
            "wifi: up at {}, page at http://{}.local/",
            config.address,
            mdns::HOSTNAME
        );
    }
    park().await
}

/// Spawns `task`. A task that cannot spawn - its pool full - is a wiring mistake in this crate,
/// never an operating error: crash, and esp-backtrace prints which.
fn spawn<S>(spawner: Spawner, task: Result<SpawnToken<S>, SpawnError>, name: &str) {
    match task {
        Ok(task) => spawner.spawn(task),
        Err(error) => panic!("{name} task: {error:?}"),
    }
}

/// Nothing left for `main` to do; the tasks run on.
async fn park() -> ! {
    loop {
        Timer::after(Duration::from_secs(3600)).await;
    }
}

//! HSV-disk spiral on the ESP32-C6 devkit's RGB LED (WS2812 on GPIO8).
//!
//! Hue is the disk's angle, saturation its radius: the colour circles while it closes on the white
//! centre, then opens back out to the rim, and loops.

#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    rmt::{Rmt, RmtConfig, TxConfig},
    time::Rate,
};
use esp_hal_smartled::{RmtSmartLeds, buffer_size, color_order};
use esp_println::println;
use smart_leds::{RGB8, SmartLedsWrite, brightness, gamma, hsv::hsv2rgb};
use spiral::{MAX_HALF_TURNS, Mark, Spiral};

esp_bootloader_esp_idf::esp_app_desc!();

const LED_COUNT: usize = 1;
/// Out of 255: the bare LED at full drive hurts to look at.
const BRIGHTNESS: u8 = 24;
const STEP_MS: u32 = 60;
/// Turns from the rim to the centre, and as many back out.
const HALF_TURNS: u32 = 3;
const _: () = assert!(HALF_TURNS >= 1 && HALF_TURNS <= MAX_HALF_TURNS);
const LOG_EVERY_STEPS: u32 = 16;
/// The LED channel's tick rate; WS2812 pulse widths are counted in its ticks.
const RMT_FREQUENCY_MHZ: u32 = 80;

#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    println!("esp32-c6-rainbow: starting");

    // A rejected clock, channel or pin is a wiring mistake in this file, never an operating
    // error: crash, and esp-backtrace prints why.
    let rmt = match Rmt::new(peripherals.RMT, RmtConfig::default()) {
        Ok(rmt) => rmt,
        Err(error) => panic!("RMT rejects its default config: {error:?}"),
    };
    let tick_rate = Rate::from_mhz(RMT_FREQUENCY_MHZ);
    let channel = match rmt.tx_channel(
        peripherals.RMT_CH0,
        TxConfig::default().with_tick_rate(tick_rate),
    ) {
        Ok(channel) => channel,
        Err(error) => panic!("RMT channel 0 rejects {RMT_FREQUENCY_MHZ} MHz: {error:?}"),
    };
    let mut led =
        match RmtSmartLeds::<{ buffer_size::<RGB8>(LED_COUNT) }, _, RGB8, color_order::Grb>::new(
            esp_hal_smartled::WS2812_TIMING,
            channel,
            peripherals.GPIO8,
        ) {
            Ok(led) => led,
            Err(error) => panic!("LED driver rejects RMT channel 0 on GPIO8: {error:?}"),
        };

    let delay = Delay::new();
    let mut spiral = Spiral::new(HALF_TURNS);
    loop {
        let hsv = spiral.color();
        let color = hsv2rgb(hsv);
        let frame = brightness(gamma([color; LED_COUNT].into_iter()), BRIGHTNESS);
        if let Err(error) = led.write(frame) {
            panic!("LED write failed: {error:?}");
        }

        match spiral.mark() {
            Some(Mark::Rim) => println!("spiral: rim, heading inward"),
            Some(Mark::Centre) => println!("spiral: centre (white), heading outward"),
            None => {}
        }
        if spiral.step().is_multiple_of(LOG_EVERY_STEPS) {
            println!(
                "hue {:3} sat {:3} -> rgb({:3}, {:3}, {:3})",
                hsv.hue, hsv.sat, color.r, color.g, color.b
            );
        }

        spiral.advance();
        delay.delay_millis(STEP_MS);
    }
}

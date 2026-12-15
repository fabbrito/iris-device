//! The spiral on the LED: the WS2812 on GPIO8 through RMT, stepped by the spiral task, which logs
//! the rim, the centre and every 16th step to the console.

use embassy_time::{Duration, Timer};
use esp_hal::{
    Blocking,
    peripherals::{GPIO8, RMT, RMT_CH0},
    rmt::{Rmt, RmtConfig, TxConfig},
    time::Rate,
};
use esp_hal_smartled::{RmtSmartLeds, buffer_size, color_order};
use esp_println::println;
use smart_leds::{RGB8, SmartLedsWrite, brightness, gamma, hsv::hsv2rgb};
use spiral::{Mark, Settings, Spiral};
use static_cell::StaticCell;

use crate::shared::{self, Snapshot};

const LED_COUNT: usize = 1;
const LOG_EVERY_STEPS: u32 = 16;
/// The LED channel's tick rate; WS2812 pulse widths are counted in its ticks.
const RMT_FREQUENCY_MHZ: u32 = 80;

pub type Led =
    RmtSmartLeds<'static, { buffer_size::<RGB8>(LED_COUNT) }, Blocking, RGB8, color_order::Grb>;

/// Static: the LED's channel borrows the driver, and the spiral task outlives `main`'s frame.
static RMT_DRIVER: StaticCell<Rmt<'static, Blocking>> = StaticCell::new();

/// The LED, on RMT channel 0.
///
/// A rejected clock, channel or pin is a wiring mistake in this file, never an operating error:
/// crash, and esp-backtrace prints why.
pub fn init(rmt: RMT<'static>, channel: RMT_CH0<'static>, pin: GPIO8<'static>) -> Led {
    let rmt = match Rmt::new(rmt, RmtConfig::default()) {
        Ok(rmt) => RMT_DRIVER.init(rmt),
        Err(error) => panic!("RMT rejects its default config: {error:?}"),
    };
    let tick_rate = Rate::from_mhz(RMT_FREQUENCY_MHZ);
    let channel = match rmt.tx_channel(channel, TxConfig::default().with_tick_rate(tick_rate)) {
        Ok(channel) => channel,
        Err(error) => panic!("RMT channel 0 rejects {RMT_FREQUENCY_MHZ} MHz: {error:?}"),
    };
    match Led::new(esp_hal_smartled::WS2812_TIMING, channel, pin) {
        Ok(led) => led,
        Err(error) => panic!("LED driver rejects RMT channel 0 on GPIO8: {error:?}"),
    }
}

/// One step per `step_ms`: takes the settings the page last sent, shows the colour, publishes
/// where it stands, and - unless paused - moves on.
#[embassy_executor::task]
pub async fn spiral_task(mut led: Led) {
    let mut spiral = Spiral::new(Settings::DEFAULT.half_turns);
    loop {
        let settings = shared::settings();
        if settings.half_turns != spiral.half_turns() {
            spiral.set_half_turns(settings.half_turns);
        }

        let hsv = spiral.color();
        let color = hsv2rgb(hsv);
        let frame = brightness(gamma([color; LED_COUNT].into_iter()), settings.brightness);
        if let Err(error) = led.write(frame) {
            panic!("LED write failed: {error:?}");
        }
        shared::publish(Snapshot {
            settings,
            step: spiral.step(),
            cycle_steps: spiral.cycle_steps(),
            hue: hsv.hue,
            sat: hsv.sat,
            rgb: [color.r, color.g, color.b],
        });

        if !settings.paused {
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
        }
        Timer::after(Duration::from_millis(settings.step_ms.into())).await;
    }
}

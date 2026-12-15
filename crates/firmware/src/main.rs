//! HSV-disk spiral on the ESP32-C6 devkit's RGB LED (WS2812 on GPIO8), on the home Wi-Fi.
//!
//! Hue is the disk's angle, saturation its radius: the colour circles while it closes on the white
//! centre, then opens back out to the rim, and loops (`crates/spiral`).
//!
//! Embassy tasks: the spiral drives the LED; with Wi-Fi credentials built in (`build.rs`), the
//! connection task keeps the station joined and the network task runs the IP stack.

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_net::{Runner, StackResources};
use embassy_time::{Duration, Ticker, Timer};
use esp_alloc as _;
use esp_backtrace as _;
use esp_hal::{
    Blocking,
    clock::CpuClock,
    ram,
    rmt::{Rmt, RmtConfig, TxConfig},
    rng::Rng,
    time::Rate,
    timer::timg::TimerGroup,
};
use esp_hal_smartled::{RmtSmartLeds, buffer_size, color_order};
use esp_println::println;
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config as WifiConfig, ControllerConfig, Interface, WifiController,
    sta::StationConfig,
};
use smart_leds::{RGB8, SmartLedsWrite, brightness, gamma, hsv::hsv2rgb};
use spiral::{MAX_HALF_TURNS, Mark, Spiral};
use static_cell::StaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

const LED_COUNT: usize = 1;
/// Out of 255: the bare LED at full drive hurts to look at.
const BRIGHTNESS: u8 = 24;
const STEP_MS: u64 = 60;
/// Turns from the rim to the centre, and as many back out.
const HALF_TURNS: u32 = 3;
const _: () = assert!(HALF_TURNS >= 1 && HALF_TURNS <= MAX_HALF_TURNS);
const LOG_EVERY_STEPS: u32 = 16;
/// The LED channel's tick rate; WS2812 pulse widths are counted in its ticks.
const RMT_FREQUENCY_MHZ: u32 = 80;
/// The radio's heap beside the reclaimed bootloader RAM: esp-hal's DHCP example's size.
const HEAP_BYTES: usize = 36 * 1024;
/// A dropped station waits this long before it rejoins.
const RECONNECT_AFTER: Duration = Duration::from_secs(5);
/// Sockets the stack holds: DHCP's, and room for the web server's.
const SOCKETS: usize = 3;

/// The station's credentials, baked in by `build.rs`; `None` builds an LED-only firmware.
const WIFI: Option<(&str, &str)> = match (option_env!("WIFI_SSID"), option_env!("WIFI_PASSWORD")) {
    (Some(ssid), Some(password)) => Some((ssid, password)),
    _ => None,
};

type Led =
    RmtSmartLeds<'static, { buffer_size::<RGB8>(LED_COUNT) }, Blocking, RGB8, color_order::Grb>;

static RMT: StaticCell<Rmt<'static, Blocking>> = StaticCell::new();
static STACK_RESOURCES: StaticCell<StackResources<SOCKETS>> = StaticCell::new();

#[esp_hal::main]
async fn main(spawner: Spawner) -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    println!("esp32-c6-rainbow: starting");

    esp_alloc::heap_allocator!(#[ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);
    esp_alloc::heap_allocator!(size: HEAP_BYTES);
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    // A rejected clock, channel, pin or task is a wiring mistake in this file, never an operating
    // error: crash, and esp-backtrace prints why.
    // Static: the LED's channel borrows the driver, and the spiral task outlives `main`'s frame.
    let rmt = match Rmt::new(peripherals.RMT, RmtConfig::default()) {
        Ok(rmt) => RMT.init(rmt),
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
    let led = match Led::new(esp_hal_smartled::WS2812_TIMING, channel, peripherals.GPIO8) {
        Ok(led) => led,
        Err(error) => panic!("LED driver rejects RMT channel 0 on GPIO8: {error:?}"),
    };
    match spiral_task(led) {
        Ok(task) => spawner.spawn(task),
        Err(error) => panic!("spiral task: {error:?}"),
    }

    let Some((ssid, password)) = WIFI else {
        println!("wifi: no credentials built in (.env), LED only");
        park().await
    };

    // The SSID and password are never printed: the console is a log anyone at the desk reads.
    let Ok(ssid) = ssid.try_into() else {
        panic!("WIFI_SSID is longer than an SSID can be");
    };
    let Ok(password) = password.try_into() else {
        panic!("WIFI_PASSWORD is longer than a password can be");
    };
    let station = WifiConfig::Station(
        StationConfig::default()
            .with_ssid(ssid)
            .with_authentication(AuthenticationMethodConfig::Wpa2Personal(password)),
    );
    let controller = match WifiController::new(
        peripherals.WIFI,
        ControllerConfig::default().with_initial_config(station),
    ) {
        Ok(controller) => controller,
        Err(error) => panic!("Wi-Fi controller: {error:?}"),
    };

    let rng = Rng::new();
    let seed = u64::from(rng.random()) << 32 | u64::from(rng.random());
    let (stack, runner) = embassy_net::new(
        Interface::station(),
        embassy_net::Config::dhcpv4(embassy_net::DhcpConfig::default()),
        STACK_RESOURCES.init(StackResources::new()),
        seed,
    );
    match connection_task(controller) {
        Ok(task) => spawner.spawn(task),
        Err(error) => panic!("connection task: {error:?}"),
    }
    match net_task(runner) {
        Ok(task) => spawner.spawn(task),
        Err(error) => panic!("net task: {error:?}"),
    }

    stack.wait_config_up().await;
    if let Some(config) = stack.config_v4() {
        println!("wifi: up at {}", config.address);
    }
    park().await
}

/// Nothing left for `main` to do; the tasks run on.
async fn park() -> ! {
    loop {
        Timer::after(Duration::from_secs(3600)).await;
    }
}

#[embassy_executor::task]
async fn spiral_task(mut led: Led) {
    let mut spiral = Spiral::new(HALF_TURNS);
    let mut ticker = Ticker::every(Duration::from_millis(STEP_MS));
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
        ticker.next().await;
    }
}

/// Joins the network and rejoins whenever it drops. Logs states, never the network's name.
#[embassy_executor::task]
async fn connection_task(mut controller: WifiController<'static>) {
    loop {
        match controller.connect_async().await {
            Ok(_) => {
                println!("wifi: connected");
                let _ = controller.wait_for_disconnect_async().await;
                println!("wifi: disconnected");
            }
            Err(error) => println!("wifi: connect failed: {error:?}"),
        }
        Timer::after(RECONNECT_AFTER).await;
    }
}

#[embassy_executor::task]
async fn net_task(mut runner: Runner<'static, Interface>) {
    runner.run().await;
}

//! HSV-disk spiral on the ESP32-C6 devkit's RGB LED (WS2812 on GPIO8), on the home Wi-Fi, with a
//! page to watch and steer it.
//!
//! Hue is the disk's angle, saturation its radius: the colour circles while it closes on the white
//! centre, then opens back out to the rim, and loops (`crates/spiral`).
//!
//! Embassy tasks: the spiral drives the LED; with Wi-Fi credentials built in (`build.rs`), the
//! connection task keeps the station joined, the network task runs the IP stack, and the web tasks
//! serve the page (`web/index.html`), the spiral's state, and its settings. The spiral and the web
//! meet in [`SHARED`]: the page writes settings, the spiral publishes where it stands.

#![no_std]
#![no_main]

use core::cell::Cell;

use embassy_executor::Spawner;
use embassy_net::{Runner, Stack, StackResources};
use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use embassy_time::{Duration, Timer};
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
use picoserve::{
    Router,
    extract::Json as JsonBody,
    response::{File, Json, StatusCode},
    routing::{get, get_service, post},
};
use serde::Serialize;
use smart_leds::{RGB8, SmartLedsWrite, brightness, gamma, hsv::hsv2rgb};
use spiral::{Mark, Settings, Spiral};
use static_cell::StaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

const LED_COUNT: usize = 1;
const LOG_EVERY_STEPS: u32 = 16;
/// The LED channel's tick rate; WS2812 pulse widths are counted in its ticks.
const RMT_FREQUENCY_MHZ: u32 = 80;
/// The radio's heap beside the reclaimed bootloader RAM: esp-hal's DHCP example's size.
const HEAP_BYTES: usize = 36 * 1024;
/// A dropped station waits this long before it rejoins.
const RECONNECT_AFTER: Duration = Duration::from_secs(5);
/// Connections served at once: one per web task. A browser opens a few in parallel.
const WEB_TASKS: usize = 3;
/// Sockets the stack holds: DHCP's, and one per web task.
const SOCKETS: usize = WEB_TASKS + 1;
const HTTP_PORT: u16 = 80;
/// Per web task: TCP's windows, and picoserve's request buffer.
const TCP_BUFFER_BYTES: usize = 1024;
const HTTP_BUFFER_BYTES: usize = 2048;
const PAGE: &str = include_str!("../web/index.html");

/// The station's credentials, baked in by `build.rs`; `None` builds an LED-only firmware.
const WIFI: Option<(&str, &str)> = match (option_env!("WIFI_SSID"), option_env!("WIFI_PASSWORD")) {
    (Some(ssid), Some(password)) => Some((ssid, password)),
    _ => None,
};

type Led =
    RmtSmartLeds<'static, { buffer_size::<RGB8>(LED_COUNT) }, Blocking, RGB8, color_order::Grb>;

static RMT: StaticCell<Rmt<'static, Blocking>> = StaticCell::new();
static HTTP_CONFIG: picoserve::Config = picoserve::Config::const_default().keep_connection_alive();

/// The settings the page last sent, and where the spiral stood at its last step.
#[derive(Clone, Copy)]
struct Shared {
    settings: Settings,
    snapshot: Snapshot,
}

/// What `GET /state` answers: the settings in force and the spiral's last step.
#[derive(Clone, Copy, Serialize)]
struct Snapshot {
    settings: Settings,
    step: u32,
    cycle_steps: u32,
    hue: u8,
    sat: u8,
    /// The colour before gamma and brightness: what the LED is meant to look like.
    rgb: [u8; 3],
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
    for id in 0..WEB_TASKS {
        match web_task(id, stack) {
            Ok(task) => spawner.spawn(task),
            Err(error) => panic!("web task {id}: {error:?}"),
        }
    }

    stack.wait_config_up().await;
    if let Some(config) = stack.config_v4() {
        println!("wifi: up at {}, page on port {HTTP_PORT}", config.address);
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
    let mut spiral = Spiral::new(Settings::DEFAULT.half_turns);
    loop {
        let settings = SHARED.lock(|shared| shared.get().settings);
        if settings.half_turns != spiral.half_turns() {
            spiral.set_half_turns(settings.half_turns);
        }

        let hsv = spiral.color();
        let color = hsv2rgb(hsv);
        let frame = brightness(gamma([color; LED_COUNT].into_iter()), settings.brightness);
        if let Err(error) = led.write(frame) {
            panic!("LED write failed: {error:?}");
        }
        let snapshot = Snapshot {
            settings,
            step: spiral.step(),
            cycle_steps: spiral.cycle_steps(),
            hue: hsv.hue,
            sat: hsv.sat,
            rgb: [color.r, color.g, color.b],
        };
        SHARED.lock(|shared| {
            shared.set(Shared {
                snapshot,
                ..shared.get()
            });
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

/// One connection at a time: `GET /` the page, `GET /state` the snapshot, `POST /settings` new
/// settings - refused whole when a field is out of bounds.
#[embassy_executor::task(pool_size = WEB_TASKS)]
async fn web_task(id: usize, stack: Stack<'static>) -> ! {
    let app = Router::new()
        .route("/", get_service(File::html(PAGE)))
        .route(
            "/state",
            get(|| async { Json(SHARED.lock(|shared| shared.get().snapshot)) }),
        )
        .route(
            "/settings",
            post(|JsonBody(settings): JsonBody<Settings>| async move {
                match settings.validate() {
                    Ok(settings) => {
                        SHARED.lock(|shared| {
                            shared.set(Shared {
                                settings,
                                ..shared.get()
                            });
                        });
                        Ok(Json(settings))
                    }
                    Err(error) => Err((StatusCode::BAD_REQUEST, error.message())),
                }
            }),
        );
    let mut tcp_rx = [0; TCP_BUFFER_BYTES];
    let mut tcp_tx = [0; TCP_BUFFER_BYTES];
    let mut http = [0; HTTP_BUFFER_BYTES];
    picoserve::Server::new(&app, &HTTP_CONFIG, &mut http)
        .listen_and_serve(id, stack, HTTP_PORT, &mut tcp_rx, &mut tcp_tx)
        .await
        .into_never()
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

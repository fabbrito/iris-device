//! The station on the home Wi-Fi: joined with the credentials `build.rs` bakes in, rejoined when
//! it drops, and the IP stack it carries. Logs states and the address, never the network's name.

use embassy_executor::Spawner;
use embassy_net::{Runner, Stack, StackResources};
use embassy_time::{Duration, Timer};
use esp_hal::{peripherals::WIFI, rng::Rng};
use esp_println::println;
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config as WifiConfig, ControllerConfig, Interface, WifiController,
    sta::StationConfig,
};
use static_cell::StaticCell;

use crate::{spawn, web};

/// The station's credentials, baked in by `build.rs`; `None` builds an LED-only firmware.
const CREDENTIALS: Option<(&str, &str)> =
    match (option_env!("WIFI_SSID"), option_env!("WIFI_PASSWORD")) {
        (Some(ssid), Some(password)) => Some((ssid, password)),
        _ => None,
    };
/// A dropped station waits this long before it rejoins.
const RECONNECT_AFTER: Duration = Duration::from_secs(5);
/// Sockets the stack holds: DHCP's, mDNS's, and one per web task.
const SOCKETS: usize = web::TASKS + 2;

static STACK_RESOURCES: StaticCell<StackResources<SOCKETS>> = StaticCell::new();

/// Starts the station and the IP stack; `None` when no credentials were built in. The stack is up
/// once `wait_config_up` returns: DHCP takes a moment.
///
/// Credentials too long for Wi-Fi are a mistake in `.env`, caught on first boot: crash, without
/// printing them.
pub fn start(spawner: Spawner, wifi: WIFI<'static>) -> Option<Stack<'static>> {
    let (ssid, password) = CREDENTIALS?;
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
        wifi,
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
    spawn(spawner, connection_task(controller), "connection");
    spawn(spawner, net_task(runner), "net");
    Some(stack)
}

/// Joins the network and rejoins whenever it drops.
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

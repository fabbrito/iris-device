//! The board answers `rainbow.local` on the LAN: an mDNS responder for its IPv4 address, so the
//! page has a name that survives the router handing out another address after a reboot.

use core::{
    convert::Infallible,
    net::{Ipv4Addr, Ipv6Addr},
};

use edge_mdns::{
    HostAnswersMdnsHandler,
    buf::VecBufAccess,
    domain::base::Ttl,
    host::Host,
    io::{self, IPV4_DEFAULT_SOCKET},
};
use edge_nal::UdpSplit;
use edge_nal_embassy::{Udp, UdpBuffers};
use embassy_executor::Spawner;
use embassy_net::Stack;
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, signal::Signal};
use esp_hal::rng::Rng;
use esp_println::println;

use crate::spawn;

/// The name the board answers to, with `.local`.
pub const HOSTNAME: &str = "rainbow";
/// How long a peer may cache the answer.
const TTL_SECS: u32 = 120;
/// An mDNS packet fits one Ethernet frame.
const PACKET_BYTES: usize = 1500;

/// Spawns the responder; it waits for the stack to come up.
pub fn start(spawner: Spawner, stack: Stack<'static>) {
    spawn(spawner, mdns_task(stack), "mdns");
}

/// Answers for the address DHCP gave at boot. A lease that later moves to another address leaves
/// the answer stale until the board restarts.
#[embassy_executor::task]
async fn mdns_task(stack: Stack<'static>) {
    stack.wait_config_up().await;
    let Some(config) = stack.config_v4() else {
        println!("mdns: no IPv4 address, not answering");
        return;
    };

    // In the task, not a static: the pool is not Sync, and the task outlives the socket anyway.
    let buffers = UdpBuffers::<1, PACKET_BYTES, PACKET_BYTES>::new();
    let udp = Udp::new(stack, &buffers);
    let mut socket =
        match io::bind(&udp, IPV4_DEFAULT_SOCKET, Some(Ipv4Addr::UNSPECIFIED), None).await {
            Ok(socket) => socket,
            Err(error) => {
                println!("mdns: bind failed, not answering: {error:?}");
                return;
            }
        };
    let (recv, send) = socket.split();

    let host = Host {
        hostname: HOSTNAME,
        ipv4: config.address.address(),
        ipv6: Ipv6Addr::UNSPECIFIED,
        ttl: Ttl::from_secs(TTL_SECS),
    };
    // Signals a changed `host`; it never changes here.
    let changed = Signal::<NoopRawMutex, ()>::new();
    let mdns = io::Mdns::<_, _, _, _, _, NoopRawMutex>::new(
        Some(Ipv4Addr::UNSPECIFIED),
        None,
        recv,
        send,
        VecBufAccess::<NoopRawMutex, PACKET_BYTES>::new(),
        VecBufAccess::<NoopRawMutex, PACKET_BYTES>::new(),
        HardwareRng(Rng::new()),
        &changed,
    );
    println!("mdns: answering {HOSTNAME}.local");
    if let Err(error) = mdns.run(HostAnswersMdnsHandler::new(&host)).await {
        println!("mdns: stopped: {error:?}");
    }
}

/// esp-hal's hardware RNG, behind the `rand_core` 0.10 traits edge-mdns asks for.
struct HardwareRng(Rng);

impl rand_core::TryRng for HardwareRng {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        Ok(self.0.random())
    }

    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        Ok(u64::from(self.0.random()) << 32 | u64::from(self.0.random()))
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Infallible> {
        self.0.read(dst);
        Ok(())
    }
}

//! The page and its two routes, served on port 80 by a pool of tasks, one connection each.
//!
//! - `GET /` — the page (`web/index.html`, built into the image);
//! - `GET /state` — the [`Snapshot`](crate::shared::Snapshot), as JSON;
//! - `GET /ws` — a WebSocket pushing each new snapshot, at most every [`PUSH_EVERY`]; the page
//!   sends nothing on it;
//! - `POST /settings` — new settings as JSON, refused whole with a 400 when a field is out of
//!   bounds.

use embassy_executor::Spawner;
use embassy_net::Stack;
use embassy_time::{Duration, Timer};
use esp_println::println;
use picoserve::{
    Router,
    extract::Json as JsonBody,
    futures::Either,
    io::{Read, Write},
    response::{
        File, Json, StatusCode, WebSocketUpgrade,
        ws::{Message, SocketRx, SocketTx, WebSocketCallback},
    },
    routing::{get, get_service, post},
};
use spiral::Settings;

use crate::{shared, spawn};

/// Connections served at once: one per task. A live page holds one for as long as it is open, and
/// a browser opens a few more in parallel for the page and settings.
pub const TASKS: usize = 6;
const _: () = assert!(TASKS > shared::LIVE_PAGES);
/// The fastest a live page is fed: at 5 ms a step the spiral outruns any screen, and the link.
const PUSH_EVERY: Duration = Duration::from_millis(33);
/// A snapshot as JSON, with room to spare: about 150 bytes at its widest.
const SNAPSHOT_JSON_BYTES: usize = 256;
/// Incoming frames: the page sends none, so only pings and closes, which carry little.
const WS_IN_BYTES: usize = 128;
/// WebSocket close code "try again later", for a page over [`shared::LIVE_PAGES`].
const CLOSE_FULL: u16 = 1013;
const HTTP_PORT: u16 = 80;
/// Per task: TCP's windows, and picoserve's request buffer.
const TCP_BUFFER_BYTES: usize = 1024;
const HTTP_BUFFER_BYTES: usize = 2048;
const PAGE: &str = include_str!("../web/index.html");

static HTTP_CONFIG: picoserve::Config = picoserve::Config::const_default().keep_connection_alive();

/// Spawns the web tasks on `stack`; they wait for it to come up.
pub fn start(spawner: Spawner, stack: Stack<'static>) {
    for id in 0..TASKS {
        spawn(spawner, web_task(id, stack), "web");
    }
}

#[embassy_executor::task(pool_size = TASKS)]
async fn web_task(id: usize, stack: Stack<'static>) -> ! {
    // Built per task, not shared: a shared router's type needs nightly's impl-trait aliases.
    let app = Router::new()
        .route("/", get_service(File::html(PAGE)))
        .route("/state", get(|| async { Json(shared::snapshot()) }))
        .route(
            "/ws",
            get(async |upgrade: WebSocketUpgrade| upgrade.on_upgrade(Live)),
        )
        .route(
            "/settings",
            post(|JsonBody(settings): JsonBody<Settings>| async move {
                match settings.validate() {
                    Ok(settings) => {
                        shared::set_settings(settings);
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

/// A live page: pushes each new snapshot until the page closes or the link fails.
struct Live;

impl WebSocketCallback for Live {
    async fn run<R: Read, W: Write<Error = R::Error>>(
        self,
        mut rx: SocketRx<R>,
        mut tx: SocketTx<W>,
    ) -> Result<(), W::Error> {
        let Some(mut feed) = shared::watch() else {
            return tx.close((CLOSE_FULL, "too many live pages")).await;
        };
        let mut incoming = [0; WS_IN_BYTES];
        let reason = loop {
            match rx.next_message(&mut incoming, feed.changed()).await? {
                Either::Second(snapshot) => {
                    // The buffer holds the widest snapshot: a miss is a mistake in its size.
                    let Ok(json) = serde_json_core::to_string::<_, SNAPSHOT_JSON_BYTES>(&snapshot)
                    else {
                        panic!("a snapshot outgrew SNAPSHOT_JSON_BYTES");
                    };
                    tx.send_text(&json).await?;
                    Timer::after(PUSH_EVERY).await;
                }
                Either::First(Ok(Message::Ping(data))) => {
                    tx.send_pong(data).await?;
                }
                Either::First(Ok(Message::Close(_))) => break None,
                Either::First(Ok(_)) => {}
                Either::First(Err(error)) => {
                    println!("web: live page dropped: {error:?}");
                    break Some((error.code(), "websocket error"));
                }
            }
        };
        tx.close(reason).await
    }
}

//! The page and its two routes, served on port 80 by a pool of tasks, one connection each.
//!
//! - `GET /` — the page (`web/index.html`, built into the image);
//! - `GET /state` — the [`Snapshot`](crate::shared::Snapshot), as JSON;
//! - `POST /settings` — new settings as JSON, refused whole with a 400 when a field is out of
//!   bounds.

use embassy_executor::Spawner;
use embassy_net::Stack;
use picoserve::{
    Router,
    extract::Json as JsonBody,
    response::{File, Json, StatusCode},
    routing::{get, get_service, post},
};
use spiral::Settings;

use crate::{shared, spawn};

/// Connections served at once: one per task. A browser opens a few in parallel.
pub const TASKS: usize = 3;
pub const HTTP_PORT: u16 = 80;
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

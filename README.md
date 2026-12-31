<p align="center">
  <img
    src=".github/assets/logo.png"
    alt="iris-device mission patch: an ESP32-C6 locked in a steel chamber, its LED's colors kept inside, one cable out"
    width="240"
  >
</p>

# iris-device

Named for NASA's IRIS, the solar spectrograph that splits light into its colours - and for Iris, who
carries the rainbow.

Rust (`no_std`, esp-hal) firmware for the ESP32-C6 devkit's RGB LED: an HSV-disk spiral — rim to
white centre and back. How to work here is `AGENTS.md`; what it is meant to be, `docs/DESIGN.md`.

## Layout

| Path                 | What                                                             |
| -------------------- | ---------------------------------------------------------------- |
| `crates/firmware/`   | the board's binary: LED, console                                 |
| `crates/spiral/`     | the spiral's path, no hardware; tested on the host               |
| `docs/`              | design, vocabulary, style                                        |
| `.config/`           | the commit gate: lefthook lanes, make lanes, mise pins           |
| `mise.toml`          | the build's and the board's tools; Rust is `rust-toolchain.toml` |
| `.github/workflows/` | CI: the gate and the image build                                 |
| `.github/assets/`    | the logo                                                         |

## Setup

Needs [mise](https://mise.jdx.dev) and rustup.

```bash
make deps     # install the pinned tools
make hooks    # git hooks, once per clone
make          # every target
```

## The board

The board stays plugged into the Windows host; its UART port is shared over the network by the
RFC2217 bridge. Start it on the host (needs [uv](https://docs.astral.sh/uv/); esptool's version
follows `mise.toml`) and leave it open:

```bash
uvx --python 3.14 --from esptool==5.7.0 esp_rfc2217_server -v -p 4000 COM3
```

Replace `COM3` with the board's port. On Windows: Device Manager, **Ports (COM & LPT)**, the CH343
entry; Windows may renumber it. On Linux or macOS it is a `/dev/tty*` device. No authentication:
anyone who can reach the port can flash the board; Ctrl+C when done.

The sandbox needs `localhost:4000` allowed in its network policy. The default port is
`rfc2217://host.docker.internal:4000`; another one is `ESP_PORT=...`.

```bash
make flash    # build, image, write it
make monitor  # console; Ctrl+] quits, Ctrl+T Ctrl+R twice resets the board
```

The bridge takes one connection: quit the monitor before flashing.

## Wi-Fi and the page

Put the network in `.env` (git-ignored) before `make flash`:

```bash
WIFI_SSID=...
WIFI_PASSWORD=...
```

Once it joins, the page is at **http://iris.local/** (mDNS) on the same network; the console also
prints the address (`wifi: up at ...`), for clients without mDNS. Without `.env` the firmware builds
LED-only.

| Route            | What                                                                        |
| ---------------- | --------------------------------------------------------------------------- |
| `GET /`          | the page: the disk, the spiral's path, where it stands, the settings        |
| `GET /state`     | JSON: settings in force, step, cycle length, hue, saturation, RGB           |
| `GET /ws`        | WebSocket: the same JSON, pushed each step (at most ~30/s), 4 pages at once |
| `POST /settings` | JSON `{half_turns, step_ms, brightness, paused}`; 400 with a reason if not  |

No login: anyone on the network can steer it. Settings are not saved; a reset starts from
`spiral::Settings::DEFAULT`.

## Quality

```bash
make check    # every lane over the tree, read only
make fmt      # the same lanes, writing
make lint     # check + clippy, warnings denied
make test     # the host crates' tests (nextest)
make advisory # lints not yet adopted
```

esp-* crates are pinned to the esp-hal 1.2 set: `esp-hal-smartled` 0.18 requires `esp-hal ~1.2`.

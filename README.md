# esp32-c6-rainbow

Rust (`no_std`, esp-hal) firmware for the ESP32-C6 devkit's RGB LED: an HSV-disk spiral — rim to
white centre and back. How to work here is `AGENTS.md`; what it is meant to be, `docs/DESIGN.md`.

## Layout

| Path                 | What                                                             |
| -------------------- | ---------------------------------------------------------------- |
| `src/main.rs`        | the firmware                                                     |
| `docs/`              | design, vocabulary, style                                        |
| `.config/`           | the commit gate: lefthook lanes, make lanes, mise pins           |
| `mise.toml`          | the build's and the board's tools; Rust is `rust-toolchain.toml` |
| `.github/workflows/` | CI: the gate and the image build                                 |

## Setup

Needs [mise](https://mise.jdx.dev) and rustup.

```bash
make deps     # install the pinned tools
make hooks    # git hooks, once per clone
make          # every target
```

## The board

The board stays plugged into the Windows host; its UART port is shared over the network by the
RFC2217 bridge (`esp_rfc2217_server`, run on the host). The default port is
`rfc2217://host.docker.internal:4000`; another one is `ESP_PORT=...`.

```bash
make flash    # build, image, write it
make monitor  # console; Ctrl+] quits, Ctrl+T Ctrl+R twice resets the board
```

The bridge takes one connection: quit the monitor before flashing.

Tune the effect with the constants at the top of `src/main.rs`: `STEP_MS` (speed), `HALF_TURNS`
(turns from rim to centre), `BRIGHTNESS`.

## Quality

```bash
make check    # every lane over the tree, read only
make fmt      # the same lanes, writing
make lint     # check + clippy, warnings denied
make advisory # lints not yet adopted
```

esp-* crates are pinned to the esp-hal 1.2 set: `esp-hal-smartled` 0.18 requires `esp-hal ~1.2`.

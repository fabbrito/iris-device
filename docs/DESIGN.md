# Design

What the firmware is meant to be. Malleable until the code builds it; then the code wins and this
catches up.

## The effect

One RGB LED traces a spiral on the HSV disk: it turns at a steady rate while the radius closes from
the rim to the centre, then opens back to the rim, and the cycle repeats. Hue never jumps: a cycle
is a whole number of turns, so the wrap is seamless.

Gamma correction runs before the brightness cap, so equal steps of hue and saturation look equal.

## The page

The board joins the home Wi-Fi, answers `rainbow.local` over mDNS, and serves one page: the disk
drawn with the firmware's own colour maths, both halves of the spiral's path (the one it is on in
strong), and a dot where it stands, pushed over a WebSocket (`GET /ws`) each step, at most about 30
a second - polling `GET /state` only while the socket is down. Sliders set turns, speed and
brightness; a button pauses. Settings reach the spiral through `POST /settings`, checked whole by
`spiral::Settings::validate`.

## The code

- `crates/spiral` — the path: the colour at each step, the rim and centre marks, re-spacing to new
  turns without a jump, and the settings' bounds. Pure, so the host tests prove it.
- `crates/firmware` — the board: Embassy tasks for the spiral (LED and console), the Wi-Fi station,
  the IP stack, the web server, and the mDNS responder; `web/index.html` is the page, built into the
  image.

## The hardware

- ESP32-C6 devkit, its on-board WS2812 on GPIO8, driven by the RMT peripheral.
- The console is UART0, on the devkit's USB-to-UART port — never the native USB port, which the
  bridge does not carry.

## Invariants

- The firmware never writes flash at runtime; the image is the only state.
- A programmer error halts with a backtrace on the console; there is no operating error to recover
  from.
- The console is a log, never a control channel; the page is the one control.
- The WebSocket only pushes; settings go through `POST /settings`, where bounds are checked.
- Live pages are capped below the web tasks, so the page and settings always find a free task.
- Settings live in RAM only: a reset returns to the defaults, and nothing the page sends is kept.
- The console and the page never show the network's name or password.

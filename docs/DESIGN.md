# Design

What the firmware is meant to be. Malleable until the code builds it; then the code wins and this
catches up.

## The effect

One RGB LED traces a spiral on the HSV disk: it turns at a steady rate while the radius closes from
the rim to the centre, then opens back to the rim, and the cycle repeats. Hue never jumps: a cycle
is a whole number of turns, so the wrap is seamless.

Gamma correction runs before the brightness cap, so equal steps of hue and saturation look equal.

## The code

- `crates/spiral` — the path: the colour at each step, the rim and centre marks. Pure, so the host
  tests prove the geometry (seamless hue, saturation closing then opening, the wrap).
- `crates/firmware` — the board: shows the spiral's colour on the LED, logs to the console.

## The hardware

- ESP32-C6 devkit, its on-board WS2812 on GPIO8, driven by the RMT peripheral.
- The console is UART0, on the devkit's USB-to-UART port — never the native USB port, which the
  bridge does not carry.

## Invariants

- The firmware never writes flash at runtime; the image is the only state.
- A programmer error halts with a backtrace on the console; there is no operating error to recover
  from.
- The console is a log, never a control channel — until a design says otherwise.

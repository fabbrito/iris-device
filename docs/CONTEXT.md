# Context

Vocabulary. Name things in code, commits and issues by these terms.

## The effect

- **Disk** — the HSV colour disk: hue the angle, saturation the radius, value fixed at full.
- **Rim** — the disk's edge: saturation full, the pure rainbow.
- **Centre** — the disk's middle: saturation zero, white.
- **Step** — one LED update; the unit every duration in the firmware counts in.
- **Turn** — one trip round the disk: every hue once.
- **Half** — rim to centre, or centre to rim; a whole number of turns.
- **Cycle** — rim to centre and back; the loop the firmware repeats.
- **Spiral** — the path a cycle traces: turning while the radius closes, then opens.
- **Brightness** — the cap on the LED's drive, applied after gamma; not the disk's value.

## The bench

- **Board** — the ESP32-C6 devkit the firmware runs on.
- **Bridge** — the RFC2217 server on the maintainer's host that carries the board's serial port.
- **Image** — the one file flashed at `0x0`: bootloader, partition table, app.
- **Console** — the board's UART output, read through the bridge.

_Avoid_: "rainbow" for the cycle — the rim alone is the rainbow. "Ring" for the rim.

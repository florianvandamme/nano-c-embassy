# AGENTS.md

## Project Overview

**Nano Clock** (`nano-c-embassy`) is a bare-metal, `no_std` Rust firmware project that renders a
small dashboard on a Waveshare 7.5" e-paper display (7in5 v2) mounted on an nRF52840 board
(Cortex-M4F): a status bar, a clock, a debug message window, and a sound level meter
driven by a PDM microphone. It is built on the [Embassy](https://embassy.dev) async ecosystem.

- MCU: nRF52840 (1 MB flash, 256 KB RAM), SPI peripheral `TWISPI0` (SPI0) for the display,
  `PDM` peripheral for the microphone
- Display: `epd-waveshare` `epd7in5_v2` driver, rendered with `embedded-graphics` (mono 6x10
  font plus `u8g2-fonts` styles, white-on-black)
- Logging: `defmt` over RTT (`defmt-rtt`); panics are forwarded to the debugger via `panic-probe`
  (but no debug probe is attached — see "Conventions & Gotchas")
- The e-paper refresh is a **slow, full-frame, synchronous** operation (seconds) — a key constraint for any new display work

## Repository Layout

```
src/
  main.rs      # no_std entry: embassy_nrf::init, GPIO + SPI + PDM setup, drivers wired, tasks spawned
  display.rs   # display_task: waits for DISPLAY_UPDATE, renders status bar / debug window / clock / sound level,
               #         pushes frame to E-Paper; also owns the Font enum, render_message and STATUS_BAR_HEIGHT
  clock.rs     # draw_clock: renders the clock (static "05:28" placeholder — no time source wired up yet)
  debug.rs     # publish_debug_message + draw_debug_window (5-message log, right panel)
  sound.rs     # measure_sound_level (PDM → RMS → level 0..=4) + draw_sound_level (4 fill boxes)
  state.rs     # shared state: STATE (Mutex) + DISPLAY_UPDATE (Signal)
  environment.rs # environment sensor data and related logic
build.rs       # copies memory.x to OUT_DIR, passes -Tlink.x/-Tdefmt.x and --nmagic to the linker
memory.x       # linker memory layout (see note below)
.cargo/config.toml  # default build target + DEFMT_LOG=trace
rust-toolchain.toml # Rust 1.100 pinned, thumbv7em-none-eabihf target
README.md       # project documentation

```

There are no unit tests, integration tests, or test infrastructure (bare-metal `no_std` binary).

## Build

The build target (`thumbv7em-none-eabihf`) and `DEFMT_LOG=trace` are set in `.cargo/config.toml`,
so plain cargo commands work from the repo root. The toolchain is pinned to Rust 1.100 by
`rust-toolchain.toml` (components: rust-src, rustfmt, llvm-tools, rust-analyzer — no clippy).

```sh
cargo build             # debug build → target/thumbv7em-none-eabihf/debug/nano-c-embassy
cargo build --release   # release build (profile.release has debug = 2)
cargo fmt               # formatting
```

No flashing tooling is configured in the repo (no probe-rs config); flashing the produced
binary to the board is done with an external tool of your choice.

### Linker / memory layout

`build.rs` places `memory.x` on the linker search path (re-runs when `memory.x` changes).
`memory.x` defines:

- `FLASH`: ORIGIN `0x00010000`, LENGTH `960K` — the first **64 KB of flash is reserved**
  (bootloader); firmware must not assume address `0x00000000`.
- `RAM`: ORIGIN `0x20000000`, LENGTH `256K`

## Architecture

Embassy tasks communicate through the globals in `src/state.rs`:

- `STATE: Mutex<ThreadModeRawMutex, State>` — holds `messages: Vec<String<64>, 5>` (debug log,
  newest last) and `sound_level: u8` (0..=4)
- `DISPLAY_UPDATE: Signal<ThreadModeRawMutex, ()>` — tells the display task to refresh

Flow:

1. `main` (`src/main.rs`) initializes the chip, binds the `TWISPI0` and `PDM` interrupts, wires
   the display pins and mic power, creates the `Epd7in5` driver, starts the PDM stream, spawns
   the two tasks, then idles in an infinite loop. `main` does **not** draw an initial frame —
   the screen stays blank until the first `DISPLAY_UPDATE` signal arrives.
2. `measure_sound_level` (`src/sound.rs`) is the sound producer: every 15 s it collects 256 PDM
   samples, computes the RMS (`libm::sqrtf`, no_std math) and maps it to level 0..=4
   (thresholds 10 / 100 / 500 / 10000). Only if the level *changed* does it lock `STATE`, write
   `sound_level`, release, then call `DISPLAY_UPDATE.signal(())`.
3. `display_task` (`src/display.rs`) loops: awaits `DISPLAY_UPDATE`, briefly locks `STATE` to
   copy out `messages` + `sound_level`, renders a fresh `Display7in5` framebuffer — status bar,
   debug window, clock, sound level — then calls the **blocking** `update_and_display_frame`.

Frame layout on the 800×480 panel:

- **Status bar**: top 26 px (`STATUS_BAR_HEIGHT`), full-width border, status icons at the top right
  (open_iconic glyphs; one of them is only drawn when `is_connected`, currently hardcoded `true`).
- **Debug window**: right half, x 400..800, y 30..120 — up to 5 logged messages.
- **Clock**: centered (currently the static "05:28" placeholder from `clock.rs`).
- **Sound level**: left area, label at (40, 40) + four 30 px boxes at (40, 60) that fill
  left-to-right with the level.

Pin map (documented in `main.rs`): display BUSY `P0.23`, CS `P1.02`, DC `P0.27`, RST `P0.21`,
PWR `P1.14` (driven high); mic power `P0.17` (driven high), PDM pins `P0.26` / `P0.25`.
SPI is TX-only at 4 MHz, mode 0, MSB first (SCK `P0.13`, MOSI `P1.01`).

## Conventions & Gotchas

- **Task pattern**: tasks are `#[embassy_executor::task]` async fns spawned with
  `Spawner::spawn` (embassy-executor 0.10 style, executor-thread + executor-interrupt features).
  Use the same pattern for new tasks. Peripheral drivers are passed to their task by value —
  each peripheral (SPI + display, PDM) is owned by exactly one task.
- **Shared state**: use `embassy_sync` with `ThreadModeRawMutex` as the mutex/signal raw
  implementation, mirroring `state.rs`.
- **Mutex discipline in the display path**: lock `STATE` only long enough to copy data out;
  never hold the lock across the seconds-long E-Paper `update_and_display_frame` call.
- **E-Paper is full-frame and slow**: every update rewrites the whole display and takes
  seconds. Batch changes; do not update on every tick.
- **`DISPLAY_UPDATE` is a lossy `Signal`**: a signal sent while the display task is mid-refresh
  (or in the tiny window between refresh and re-arming the wait) is dropped, and that update
  then waits up to one sound sample cycle (15 s). Fine at the current cadence; if updates must
  never be skipped, switch to a `Channel` or a dirty-flag re-check after each refresh.
- **Drawing**: use the `render_message(screen, text, point, Option<Font>)` helper from
  `display.rs` for text. The `Font` enum picks between the embedded-graphics mono 6x10 font and
  `u8g2-fonts` styles (`Regular`/`Logisoso`/`IconicEmbedded`). Icons drawn with `IconicEmbedded`
  are single font characters — a glyph is just the character (e.g. `"J"`, `"I"` in the status
  bar), not an image.
- **embedded-graphics 0.8 API** is used: `Color::White`/`Color::Black`,
  `MonoTextStyleBuilder`, `Text::with_text_style`, `PrimitiveStyleBuilder`/`Rectangle`,
  `TextStyleBuilder` with `Baseline::Top`.
- **Timing**: embassy-time runs at 32 768 Hz tick (`tick-hz-32_768`), driven by RTC1
  (`time-driver-rtc1`).
- Keep the repo's no_std/no_main shape: no `std`, no `println!`. There's no debug probe, so RTT
  log output is unobservable — write to the screen if needed (that's what
  `publish_debug_message` / `draw_debug_window` exist for; note `publish_debug_message` is
  currently unused).

# DEEPCODE.md

## Goal

> Prefilled from `.github/prompts/plan-pcf8584BusSimulation.prompt.md` and the
> current state of `MIGRATION.md`. **Edit freely — items marked `[CONFIRM]`
> are my inferences, not your statements.**

**End goal:** Build a Pico (RP2040) firmware that **drives a real PCF8584
I²C bus controller** over a parallel GPIO bus (D0–D7, A0, WR/CS, Reset, PIN5
busy-readback), where the surrounding **control logic is simulated in software**
using the existing 74HC chip primitives (`hc74` flip-flop, `hc393` counter,
`hc157` mux, `hc4017`) plus generic gates and pulse generators. The PCF8584 in
turn drives **VK16K33-based 14-segment alphanumeric display modules** (4-char
AliExpress units). The simulated logic plays the role of a hard-wired sequencer
that steps through ROM (init sequences, character lookup) and RAM (per-display
write sequences) and feeds the PCF, handshaking on PIN5.

**Architecture in one line:** Pico GPIO → real PCF8584 → real I²C → real
VK16K33 displays; everything *between* the Pico's main loop and the GPIO is
simulated digital logic (FF + counter + mux + gates + pulse shapers).

**Pin map (decided, per plan prompt):**

- Data D0–D7: GP9, GP10, GP11, GP12, GP13, GP18, GP19, GP20 (output)
- Address A0: GP21 (output)
- Control WR/CS: GP8, Reset: GP7 (output)
- Readback PIN5 (PCF busy): GP16 (input)
- External inputs: INIT GP27, VIDEO_OUT GP26
- Heartbeat LED: GP25

**Word format (decided):** 16-bit words, 8-bit address space (256 words),
shared ROM/RAM addressing. Bits 0–7 = PCF data, Bit 8 = A0, Bit 9 = PIN_NEEDED,
Bit 15 = EOR (end-of-record). Bits 10–14 reserved/undefined in the plan.

**Current focus:** Finish the layered-architecture refactor tracked in
`MIGRATION.md` so the simulation infrastructure is stable enough to host the
control-logic state machine. Specifically: introduce a `Chip` trait + `AnyChip`
enum, move per-chip timing constants into their chip modules, and add a
board↔sim bridge so `main.rs` becomes a pure composition root. Refactor is
**paused at the end of Step 2** pending answers to `MIGRATION.md` Q2/Q3/Q4/Q7/Q9
and confirmation of Q5/Q6/Q8.

**Out of scope (initially, per the plan prompt):**

- External RAM/ROM chips — everything lives in Pico flash/RAM.
- Automatic VIDEO_OUT triggering — manually set for now; later automatic when
  segment data changes.
- The other half of the plan prompt that wasn't sampled here (chip-level
  decomposition details, full register-map sketch, I²C timing requirements);
  read the prompt directly when working those areas.

**Known open issues in the plan itself:**

- 74HC74 RESET path: EOR must be generated as a positive pulse and then
  inverted to produce the active-LOW async reset at the FF.
- 74HC393 CP1: must be `NOT(AND(Q, Clock, PIN_OK))` so the counter advances on
  the falling edge only when Q and PIN_OK are HIGH.

Both of these are documented in the plan prompt's "Korrektur erforderlich"
section and need to be implemented when the corresponding logic blocks are
built.

**Verification path (per plan prompt):**

1. `cargo build` for `thumbv6m-none-eabi` clean.
2. Flash and watch defmt logs (counter state, ROM/RAM addresses, GPIO values).
3. Logic-analyzer trace of D0–D7, A0, WR/CS, Reset pulses.
4. PCF8584 responds to writes (oscilloscope on data lines).
5. VK16K33 displays show ROM test pattern after INIT, then RAM-driven content.

**Constraints / preferences:**

- Embedded `no_std`, no `alloc` — `heapless` only.
- Embassy async model; no blocking sleeps. `Timer::after_*` / `Duration` only.
- `defmt` for all logging; never `println!` / `dbg!`.
- Don't touch `memory.x` unless deliberately changing the linker layout.
- Datasheets in `datasheets/` are the source of truth for chip behavior — only
  `74HC393.PDF` is present today; see `MIGRATION.md` Q3 for the others.
- `main.rs.copy_no_queue` is a deliberate pre-queue snapshot — leave it as
  reference until Q9 is resolved.

**`[CONFIRM]` items I'm still unsure about:**

- Whether the plan prompt is fully authoritative or whether you've revised the
  pin map / word format since it was written.
- How many VK16K33 displays the system targets, and whether the RAM layout
  (5-word sequences per display) implies a fixed display count or is dynamic.
- Clock frequency: prompt says "8 MHz → 1 MHz, later configurable for tests"
  but doesn't lock in the SCL target or the divider ratio.

---

## Current Refactor Goal

The project-level goal above (drive a real PCF8584 from simulated control
logic) needs a clean, stable simulation foundation underneath it. The current
refactor — tracked step-by-step in `MIGRATION.md` — restructures the existing
code into four sharply-separated layers, each with one job.

**File-layout intent after the refactor:**

- **`src/chips/<name>.rs`** — one file per chip. Each file owns *both* the
  data definition of that chip (its pins, internal state, timing constants)
  *and* its behavior (how it reacts to input changes and what it schedules
  on its outputs). Today the data lives in `chips/*.rs` but the behavior
  lives in `simulator.rs`; the refactor pulls behavior back home.

- **`src/gates/`** — same shape as `chips/` but for primitive logic gates
  (`Not`, `And2`, `Or2`, `Nand4`, etc.) and pulse shapers. Each gate kind
  carries its own delay (from the existing `DELAY_*_NS` constants in
  `timing.rs`); the catch-all `GATE_PROP_NS` goes away.

- **`src/circuits.rs`** — the wiring diagram. Declares which chips and gates
  exist for a given circuit, which named nets connect them, and how their
  pins map to those nets. Holds the `Circuit` value that the simulator runs.
  Knows *what is connected to what* but nothing about *how anything works*.
  Net constants follow the `NET_*` upper-snake convention (e.g., `NET_CLK`,
  `NET_PIN5`, `NET_LED_HEARTBEAT`).

- **`src/board.rs`** — the bridge to physical reality. Defines which RP2040
  GPIO pins are inputs and which are outputs, configures them, and exposes
  them to the rest of the system. Owns the GPIO↔simulator bridge task: it
  polls real inputs and pushes `(net, level, time)` events into a channel
  for the simulator, and subscribes to simulator nets to drive real outputs.
  Knows nothing about chip internals or circuit topology — only "this pin
  is an input wired to that named net."

- **`src/simulator.rs`** — the event-driven engine. Knows that chips have
  inputs, outputs, and a way to react when an input changes, but treats
  every chip uniformly through a `Chip` trait (with an `AnyChip` enum for
  static dispatch). Gets the list of chips and the wiring from `circuits.rs`.
  Does not know that a `Hc4017` is a decade counter or that a `Hc74` is a
  flip-flop — only that they implement `Chip`. Owns the event queue,
  sim-time policy, and net-subscription API.

- **`src/main.rs`** — the composition root. Initializes Embassy, constructs
  a `Board`, a `Circuit`, and a `Simulator`, wires the bridge channel
  between them, spawns tasks, and starts the simulator. Optionally
  subscribes to named nets for debug logging via `defmt`. No business
  logic of its own.

**Why this layering:** the PCF8584 control logic the project ultimately
needs will be a substantial circuit (flip-flop + counter + mux + multiple
gates + pulse generators + memory). Building it on top of a simulator that
hardcodes every chip type by name (the current state) doesn't scale.
Once the `Chip` trait exists, adding new chip models is a single file and
a single `circuits.rs` entry — no engine changes required.

**Decisions locked in for this refactor** (from `MIGRATION.md` Q&A):

- Start the per-chip migration with `hc393` (simplest).
- Datasheets for all four chips now live in `./datasheets/`.
- Capacities: `MAX_EDGES_PER_EVENT = 16`, `MAX_CHIPS = 32`, `MAX_PINS = 64`,
  `MAX_EVENTS = 256`, GPIO↔sim channel capacity = 8.
- Gate delays: per-gate-kind from the `DELAY_*_NS` constants in `timing.rs`;
  the single `GATE_PROP_NS` is removed.
- Net constants: `NET_*` upper-snake in `circuits.rs`.
- Bridge model: channel-mediated, board task → simulator task.
- `main.rs.copy_no_queue` archives to `docs/archive/` at final cleanup.
- No pre-refactor logic-analyzer baseline exists; smoke test is "4017
  demo's LED still blinks plausibly."

---

## Project Overview

`pico_pcf8584_test` is an embedded Rust project targeting the **Raspberry Pi Pico (RP2040)**. Based on the file structure and naming, it appears to be a **hardware simulator / digital logic emulator** running on the Pico, with a focus on simulating the **PCF8584 I²C bus controller** alongside discrete 74-series logic chips.

The `src/chips/` directory implements behavioral models of common CMOS logic ICs:

- **74HC157** — quad 2-input multiplexer
- **74HC393** — dual 4-bit binary counter
- **74HC4017** — decade counter / Johnson counter
- **74HC74** — dual D-type flip-flop

These chips are combined on a virtual `board` with `circuits`, driven by a `simulator` with explicit `timing` semantics. The presence of `datasheets/74HC393.PDF` and `.github/prompts/plan-pcf8584BusSimulation.prompt.md` confirms the intent: cycle-accurate (or at least event-driven) digital logic simulation as a stepping stone toward emulating PCF8584 bus behavior.

## Tech Stack

- **Language:** Rust (edition 2024)
- **Target:** `thumbv6m-none-eabi` (RP2040 / Cortex-M0+) — inferred from `embassy-rp` with `rp2040` feature
- **Async runtime:** [Embassy](https://embassy.dev/)
  - `embassy-executor` 0.10 — thread-mode executor on Cortex-M
  - `embassy-time` 0.5 — async timing primitives
  - `embassy-rp` 0.10 — RP2040 HAL with time driver and critical-section impl
  - `embassy-sync` 0.8 — sync primitives (channels, signals, mutexes)
- **Cortex-M runtime:** `cortex-m` 0.7, `cortex-m-rt` 0.7
- **Logging:** `defmt` + `defmt-rtt` (RTT-based structured logging)
- **Panic handler:** `panic-probe` (prints panics via defmt)
- **Collections:** `heapless` 0.9 — no-alloc data structures
- **Critical sections:** `critical-section` 1.2

No `std`, no heap allocator (heapless only).

## Project Structure

```
src/
├── main.rs                  # Entry point; Embassy executor setup, board wiring
├── main.rs.copy_no_queue    # Backup/alternate variant (no-queue scheduling)
├── board.rs                 # Top-level board: instantiates and connects chips
├── circuits.rs              # Higher-level circuit composites built from chips
├── simulator.rs             # Event-driven simulation engine
├── timing.rs                # Propagation delays, clock/timebase definitions
├── types.rs                 # Shared types: signals, pins, levels, nets
├── chips/
│   ├── mod.rs               # Re-exports
│   ├── hc157.rs             # 74HC157 quad 2:1 mux model
│   ├── hc393.rs             # 74HC393 dual 4-bit counter model
│   ├── hc4017.rs            # 74HC4017 decade counter model
│   └── hc74.rs              # 74HC74 dual D flip-flop model
└── gates/
    └── mod.rs               # Primitive logic gate models (AND/OR/NOT/etc.)

datasheets/74HC393.PDF       # Reference datasheet
.github/prompts/             # AI planning prompt for PCF8584 bus simulation
.cargo/config.toml           # Target triple + runner (likely probe-rs/elf2uf2)
.vscode/launch.json          # Debug config (probe-based)
memory.x                     # Linker script: RP2040 flash/RAM layout
```

## Build & Run

This is a `no_std` embedded binary. `.cargo/config.toml` should pin the target and define a runner.

**Build:**
```bash
cargo build --release
```

**Flash & run (typical Embassy/RP2040 workflow):**
```bash
cargo run --release
```
The runner is almost certainly `probe-rs run --chip RP2040` (for SWD via a debug probe) or `elf2uf2-rs -d` (for BOOTSEL drag-and-drop). Check `.cargo/config.toml` to confirm.

**Debug logs:** `defmt-rtt` streams logs over RTT — `probe-rs` decodes them automatically.

**VS Code debugging:** `.vscode/launch.json` is configured; use the Run & Debug panel.

## Conventions & Notes for AI Assistants

- **Edition 2024** — newer language features (e.g., updated closure capture rules, `gen` blocks if enabled) are available.
- **No `std`, no `alloc`.** Use `heapless::Vec`, `heapless::String`, fixed-capacity buffers. Never reach for `Box`, `Vec`, `String`, `HashMap` from std.
- **No `println!`/`dbg!`.** Use `defmt::info!`, `defmt::debug!`, `defmt::trace!`. Format strings must use defmt's syntax (e.g., `{=u32}`, `{:?}` for `Format` impls).
- **Embassy async model.** Tasks are `#[embassy_executor::task]`, spawned via the executor in `main`. Time-based delays use `embassy_time::Timer` / `Duration`, not blocking sleeps.
- **Simulation architecture.** The simulator in `simulator.rs` is event-driven: chip models react to net-level changes, schedule future events through `timing.rs`. When adding a new chip, mirror the pattern in `chips/hc*.rs` — a struct holding internal state plus a `tick`/`update` method consuming inputs and producing scheduled outputs.
- **`main.rs.copy_no_queue`** is a deliberate backup of an earlier variant without the event queue. Do not edit it as if it were live code; treat it as a reference snapshot.
- **`memory.x`** defines flash/RAM regions for the RP2040 — modifying it can break boot. Leave alone unless adjusting the linker layout intentionally.
- **End goal (per `.github/prompts/plan-pcf8584BusSimulation.prompt.md`):** simulate the PCF8584 I²C bus controller's behavior using the existing chip-level primitives. New work should generally serve that direction.
- **Datasheets in `datasheets/`** are the source of truth for chip behavior — consult them (not just memory) before modifying or adding chip models, especially for timing parameters and edge-case behavior (async clear, propagation delay, setup/hold).
- **`target/` is build output** — never commit or hand-edit; ignore when reasoning about source.
- **`code.zip`** in the project root is likely an archived snapshot; not part of the build.
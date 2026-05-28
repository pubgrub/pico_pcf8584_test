# Refactor Migration Notes

Tracks the layered-architecture refactor of `pico_pcf8584_test`.

## Role tags legend

- **chip-internal** — behavior, state, and timing of a single IC. Lives in `src/chips/<name>.rs` (or `src/gates/`).
- **wiring** — declarative description of which chips/gates exist and how their pins connect to nets. Lives in `src/circuits.rs`.
- **engine** — event queue, scheduling, time advancement, dispatch to chip models. Lives in `src/simulator.rs`. Does **not** know how any chip works internally.
- **physical-IO** — real RP2040 GPIO: buttons, LEDs, external clocks, debug pins. Lives in `src/board.rs`.

`main.rs` is the composition root: it constructs `Board`, `Circuit`, `Simulator`, spawns Embassy tasks, and may subscribe to nets for debug/logging.

---

## Step 1 — Audit of current responsibilities

### `src/main.rs`

| Item | Current role | Tag(s) |
|---|---|---|
| `mod` declarations | module wiring | (structural) |
| `embassy_rp::init` | hardware init | physical-IO |
| `BoardIo::new(p.PIN_26, p.PIN_27, p.PIN_25)` | GPIO setup | physical-IO |
| `Simulator::new()` | engine instantiation | engine |
| `build_demo_circuit(&mut sim)` | wiring entry | wiring |
| `REAL_MS_PER_SIM_NS` arithmetic | timing policy | engine (currently leaked into main) |
| `sim.schedule_abs(... PIN_CLK ...)` on button A edge | input event injection | physical-IO ↔ engine bridge |
| `sim.schedule_abs(... PIN_RESET ...)` on button B change | input event injection | physical-IO ↔ engine bridge |
| `sim.run_until(target_sim_ns)` | engine step | engine |
| `active_4017_state(&sim)` | wiring-aware debug probe | wiring (helper) |
| `board.set_led(sim.pin(PIN_Q0).as_bool())` | output bridge | physical-IO ↔ engine bridge |
| `Timer::after_millis(10)` loop pacing | scheduling policy | main / engine policy |

**Leaks:** main directly references `PIN_CLK`, `PIN_RESET`, `PIN_Q0`, `PIN_Q9` constants from `simulator.rs` — wiring-specific net IDs in the engine module.

### `src/board.rs`

| Item | Current role | Tag |
|---|---|---|
| `BoardIo` struct | owns `Input`/`Output` peripherals | physical-IO |
| `BoardIo::new(PIN_26, PIN_27, PIN_25)` | pin config, pull-ups, default level | physical-IO |
| `read_button_a` / `read_button_b` | input sampling | physical-IO |
| `set_led` | output drive | physical-IO |

**Notes:** Hardcoded pin types (`PIN_25`, `PIN_26`, `PIN_27`); no abstraction over multiple LEDs or buttons. `set_led` always sets high then conditionally low — minor logic quirk, behaviorally correct but worth tidying.

### `src/circuits.rs`

| Item | Current role | Tag |
|---|---|---|
| `build_demo_circuit(sim)` | declares inputs + instantiates `hc4017`, `hc74` with wire bindings | wiring |
| `active_4017_state(sim)` | reads sim pin state by net | wiring helper |
| Imports of `PIN_*` constants | references net IDs defined in `simulator.rs` | wiring (but constants live in wrong module) |

**Leaks:** Net-ID constants (`PIN_CLK`, `PIN_RESET`, `PIN_Q0..9`, `PIN_NC`) are defined in `simulator.rs` but logically belong here (or in `types.rs`) — they are wiring concerns, not engine concerns.

### `src/simulator.rs`

| Item | Current role | Tag |
|---|---|---|
| `MAX_PINS`, `MAX_EVENTS`, `MAX_HC4017`, `MAX_HC74`, `MAX_HC157`, `MAX_HC393`, `MAX_GATES` | engine capacity limits | engine |
| `PIN_CLK`, `PIN_RESET`, `PIN_NC`, `PIN_Q0..Q9` | net-ID constants | **wiring** (currently misplaced in engine) |
| `SimEvent`, `PinState` | engine event/state types | engine |
| `Simulator` struct with per-chip-type Vecs (`hc4017`, `hc74`, `hc157`, `hc393`, `gates`) | engine **knows every chip type by name** | engine + chip-internal leak |
| `add_hc4017`, `add_hc74`, `add_hc157`, `add_hc393`, `add_gate` | one builder per chip type | engine + leak |
| `schedule_abs`, `pin`, `run_until` | engine API | engine |
| `dispatch_to_chips` | hardcoded match-by-chip-type dispatch calling `evaluate_hcXX` directly | **major leak**: engine knows every chip's evaluate fn |

**Major leak:** `Simulator` has direct typed knowledge of every chip module. This is exactly what the refactor must eliminate via a `Chip` trait + enum-dispatch `AnyChip`.

### `src/timing.rs`

| Item | Current role | Tag |
|---|---|---|
| `REAL_MS_PER_SIM_NS` | sim↔real-time ratio | engine |
| `HC4017_PROP_*` | hc4017 timing constants | **chip-internal** (misplaced) |
| `HC74_PROP_*`, `HC74_SETUP_D_NS` | hc74 timing | **chip-internal** (misplaced) |
| `HC157_PROP_*` | hc157 timing | **chip-internal** (misplaced) |
| `HC393_PROP_*` | hc393 timing | **chip-internal** (misplaced) |
| `GATE_PROP_NS` | generic gate delay | gates module |

**Major leak:** Each chip's propagation/setup constants live in a shared module instead of inside their chip file. After refactor, only the cross-cutting `REAL_MS_PER_SIM_NS` (or its replacement) should remain here, or this file disappears.

### `src/types.rs`

| Item | Current role | Tag |
|---|---|---|
| `PinId = u8` | shared ID type | shared |
| `LogicLevel` (+ `from_bool`, `as_bool`, `invert`) | shared signal level | shared |
| `SimError` (`QueueFull`, `PinOutOfRange`, `ChipListFull`) | engine error enum | shared / engine |

**Notes:** `LogicLevel` also has a `Default` impl in `chips/hc74.rs` — orphan/leak. Should move here.

### `src/chips/mod.rs`

Just re-exports submodules. Trivial.

### `src/chips/hc4017.rs`

| Item | Current role | Tag |
|---|---|---|
| `Hc4017Wires` | pin bindings | wiring-facing chip API |
| `Hc4017State` | internal state | chip-internal |
| `evaluate_hc4017(wires, state, pin_state, now, scheduler)` | step function called by engine | chip-internal |
| Uses `crate::simulator::PinState` | **back-reference into engine** | leak |
| Uses `HC4017_PROP_*` from `timing.rs` | timing constants outside the chip | leak |

### `src/chips/hc74.rs`

Same shape as hc4017. Additional issue: defines `impl Default for LogicLevel` here (orphan; belongs in `types.rs`).

### `src/chips/hc157.rs`

Same shape. Suspicious code: `if !matches!(src, _) || src as u8 != state.last_y[i] as u8` — `matches!(_, _)` is always true so `!matches!(...)` is always false; the change-detection collapses to the `as u8` comparison. Behaviorally OK but dead branch — flag for cleanup.

### `src/chips/hc393.rs`

Same shape. Clean.

### `src/gates/mod.rs`

| Item | Role | Tag |
|---|---|---|
| `Gate` enum (And/Or/Xor/Nand/Nor/Xnor/Not/Buf) | gate kind | chip-internal |
| `GateWires`, `GateState` | wires + state | chip-internal |
| `evaluate_gate(...)` | step function | chip-internal |
| Same dead `!matches!(state.last_y, _)` pattern as hc157 | bug-ish | flag for cleanup |
| `GATE_PROP_NS` referenced from `timing.rs` | timing constant outside | leak |

---

## Overlaps & leaks (Step 1g)

| # | Leak | From | Should live in | Resolution direction |
|---|---|---|---|---|
| L1 | Net-ID constants `PIN_CLK`, `PIN_RESET`, `PIN_Q0..Q9`, `PIN_NC` | `simulator.rs` (engine) | `circuits.rs` (wiring) | move; engine only knows `NetId`, not which net is which |
| L2 | Per-chip timing constants `HC4017_PROP_*`, `HC74_PROP_*`, `HC157_PROP_*`, `HC393_PROP_*` | `timing.rs` (shared) | inside each chip's file | move into chip module as `pub(crate) const` |
| L3 | `GATE_PROP_NS` | `timing.rs` | `gates/mod.rs` | move |
| L4 | `Simulator` has per-chip Vecs and per-chip `add_*` builders | `simulator.rs` | replaced by generic `Vec<AnyChip, M>` | introduce `Chip` trait + `AnyChip` enum |
| L5 | `dispatch_to_chips` hardcodes every chip module | `simulator.rs` | replaced by `for c in chips { c.on_event(...) }` | trait-based dispatch |
| L6 | `crate::simulator::PinState` referenced from inside chip files | `chips/*.rs` | a neutral type, e.g. `types::PinState` or passed via trait-method args | move `PinState` to `types.rs` OR make chips take only the levels they need via a small read-only view |
| L7 | `impl Default for LogicLevel` defined inside `chips/hc74.rs` | chip file | `types.rs` | move |
| L8 | `REAL_MS_PER_SIM_NS` and real-time pacing logic in `main.rs` loop | `main.rs` | engine (e.g., `Simulator::run_until_real_deadline`) | engine owns sim-time policy; main only awaits |
| L9 | Input-edge → `schedule_abs(PIN_CLK ...)` mapping in `main.rs` | `main.rs` | board↔sim bridge in `board.rs` (named net accessor) + a bridge task | `board.button_clock().on_press(|| circuit.net("CLK").pulse())` style |
| L10 | Output mirror `board.set_led(sim.pin(PIN_Q0).as_bool())` in `main.rs` | `main.rs` | same bridge task subscribing to a named net | reduces main to composition + spawn |
| L11 | Hardcoded dead `!matches!(_, _)` change-detection pattern | `hc157.rs`, `gates/mod.rs` | replace with plain `!=` once `LogicLevel: PartialEq` is in scope (it already is) | cleanup during per-chip migration |
| L12 | Per-chip `MAX_HC4017`, `MAX_HC74`, `MAX_HC157`, `MAX_HC393`, `MAX_GATES` capacities | `simulator.rs` | replaced by single `MAX_CHIPS` (or `M` for `AnyChip` vec) | engine doesn't need per-type capacities once trait-based |

---

## Step 2 — Module contracts

### `src/chips/<name>.rs` (and `src/gates/<name>.rs`)

**Owns:** the behavioral model of one IC family.

**Must contain:**
- The chip's wire-binding struct (e.g., `Hc4017Wires`) — pure data, public.
- The chip's internal state struct (e.g., `Hc4017State`) — fields may be `pub(crate)` or private; the struct itself public so wiring can hold it.
- All timing constants the chip needs (`HC4017_PROP_*`) as `pub(crate) const`.
- An `impl Chip for HcXXX` implementing the `Chip` trait (see Step 4).
- Any helper functions used only by this chip's evaluate logic — private.

**Must NOT:**
- Reference `crate::simulator::*` (no upward dependency on the engine).
- Reference other chip modules.
- Reach into board / circuits / main.
- Define `Default` for shared types like `LogicLevel`.

**May:**
- Use `crate::types::*` (PinId, NetId, LogicLevel, ScheduledEdge, SimError).
- Use `defmt` for chip-local logging.

### `src/circuits.rs`

**Owns:** the declarative description of a specific circuit — which chips/gates exist and how their pins map to nets.

**Must contain:**
- `pub const NET_*: NetId = ..` for every named net in the circuit.
- A `Circuit` struct holding `heapless::Vec<AnyChip, M>` plus the nets table.
- A constructor (`Circuit::new()` or `build_demo_circuit()`) that registers nets and chip instances, returning a fully-wired `Circuit`.
- Wiring-aware debug helpers (e.g., `active_4017_state`) that look up net state by named ID.

**Must NOT:**
- Implement chip behavior.
- Drive the event loop.
- Touch GPIO peripherals.

### `src/simulator.rs`

**Owns:** the event-driven simulation engine.

**Must contain:**
- `Event { net, level, at, seq }` with deterministic tiebreaker.
- `Simulator` struct holding an event queue + a `Circuit` (or borrowing one).
- `Simulator::schedule(at, net, level)`, `step()`, `run_until(deadline_ns)`, `run_forever()`.
- A subscription API (`subscribe(NetId, …)`) for debug observers.
- The sim-time / real-time policy (`REAL_MS_PER_SIM_NS` or equivalent).

**Must NOT:**
- Know any concrete chip type by name (only `AnyChip` via the `Chip` trait).
- Know about GPIO, buttons, LEDs.
- Hardcode net-ID constants.

### `src/board.rs`

**Owns:** the physical RP2040 IO map.

**Must contain:**
- `Board` struct holding `Input`/`Output` peripherals.
- `Board::new(peripherals…)` constructor.
- Per-pin accessor methods (`read_button_a`, `set_led_heartbeat`, …).
- The GPIO↔simulator bridge task that:
  - polls inputs and pushes `schedule(at, net, level)` calls into a channel,
  - subscribes to output nets and drives LEDs accordingly.
- Named-net constants for board-relevant nets (e.g., `NET_CLK_BUTTON`, `NET_LED_HEARTBEAT`) so main/circuit can bind to them.

**Must NOT:**
- Implement chip behavior.
- Hold the event queue.

### `src/main.rs`

**Owns:** composition root and runtime spawn.

**Must contain:**
- `embassy_rp::init`, `Board::new(...)`, `Circuit::new(...)`, `Simulator::new(circuit)`.
- Wiring of the bridge channel between `Board` and `Simulator`.
- `spawner.spawn(...)` for any board/sim tasks.
- `sim.run_forever().await` (or equivalent).
- Optional debug subscriptions logging named nets via `defmt`.

**Must NOT:**
- Contain wiring logic (chip instantiation).
- Contain GPIO configuration details.
- Manually drive the event loop with `Timer::after_millis(10)`-based polling — the engine owns its pacing.

---

## Overlap resolutions (Step 2f)

| Leak | Resolution | Status |
|---|---|---|
| L1 net-IDs | Move all `PIN_*` constants from `simulator.rs` to `circuits.rs`; rename `PinId` → `NetId` semantically (keep `PinId` for chip-pin indexing if useful). | **needs owner confirmation** on naming (see Q6) |
| L2 chip timings | Move each chip's `*_PROP_*` constants into its chip file. | clear |
| L3 gate timing | Move `GATE_PROP_NS` into `gates/mod.rs`. | clear |
| L4 per-chip Vecs | Replace with `Vec<AnyChip, M>`. | needs M (see Q5) |
| L5 dispatch | Replace `dispatch_to_chips` with iteration over `&mut [AnyChip]` calling `Chip::on_event`. | clear |
| L6 `PinState` in chips | Move `PinState` to `types.rs`; chips access it only through trait method parameters. | clear |
| L7 `Default` orphan | Move `impl Default for LogicLevel` to `types.rs`. | clear |
| L8 sim-time policy in main | Move `REAL_MS_PER_SIM_NS` and the elapsed-ms→sim-ns conversion into `Simulator`; expose `run_until_real_deadline()` or `run_forever()`. | **partial** — main may still want a debug poll cadence; resolved by subscription API |
| L9 input bridging | Board exposes named events; bridge task converts them to `schedule(net, level)`. | needs Q7 (channel-mediated or direct) |
| L10 output mirroring | Bridge task subscribes to named nets and drives outputs. | same as Q7 |
| L11 dead `!matches!` | Replace with `!=` during each chip migration. | clear |
| L12 per-chip capacities | Single `MAX_CHIPS` in engine. | needs M (see Q5) |

---

## Decisions pending project-owner input

The plan's *Things to ask the project owner* (consolidated). I cannot proceed past Step 2 without answers to the items marked **blocker**.

1. **(answered by execution)** Baseline `cargo build --release` is green ✓.
2. **Smallest chip to migrate first?** My read: `hc74` and `hc157` are similar size (~108 / 142 lines). `hc393` is the smallest (~77 lines) and has the cleanest current implementation. Preference? **blocker for Step 5.**

Answer: No Preference, most simple first is fine.


3. **Datasheets for `hc157`, `hc4017`, `hc74`** — only `74HC393.PDF` is present in `datasheets/`. Fetch the others or accept current (admittedly rough — comment in `timing.rs` says "sehr grob") values? **blocker for Step 5c onward.**

Answer: Datasheets are now stored in ./datasheets. Ask if you need more

4. **Gate delay policy** — `GATE_PROP_NS = 5` is currently nonzero. Keep 5 ns, change, or move to zero with a deterministic tiebreaker? **blocker for Step 9.**

Answer: Option B - go with individual Delay Values

5. **Capacities:**
   - `MAX_EDGES_PER_EVENT` (`N` in `ScheduledEdge` vec): suggest **16** (hc4017 schedules 10 Q + 1 CO + slack = 11; round up). 
   - `MAX_CHIPS` (`M` in `AnyChip` vec): current per-type sum = 4+4+4+4+16 = 32. Suggest **32**.
   - Nets table: current `MAX_PINS = 64`. Keep **64**.
   - Event queue: current `MAX_EVENTS = 256`. Keep **256**.
   - GPIO↔sim channel: suggest **8** entries. 
   These are my **proposed defaults** — please confirm or override. **soft blocker for Steps 3c, 10, 11b, 11c, 12a, 13e.**

Answer: What does GPIO-sim channel mean. Right now we have two buttons + reset input and 8 data + a0 + PIN + reset + LED output pins: for other proposed values: do so

6. **Named-net convention** — `UPPER_SNAKE` constants (`NET_CLK`, `NET_RESET`, `NET_Q0`) prefixed `NET_`? Or short-name `&'static str` keys looked up at startup? Constants are zero-cost and `defmt`-friendly. **Proposed:** `NET_*` constants in `circuits.rs`. **soft blocker for Step 13d.**

Answer: do as proposed

7. **GPIO↔sim bridge** — direct queue push (board task calls `sim.schedule(...)` through a shared `Mutex<Simulator>`) or channel-mediated (board pushes `(net, level, at)` into an `embassy_sync::channel::Channel`, simulator task drains it)? Channel-mediated is the Embassy idiom and avoids lock contention. **Proposed:** channel-mediated, capacity 8. **blocker for Step 13e/f.**

Answer: 8 should be fine. 

8. **Pre-refactor logic-analyzer baseline** — does a capture exist of the current 4017 sequencing on hardware that we can diff against post-refactor? **blocker for Step 17a's smoke test rigor (refactor can still ship without it, but the smoke test becomes "LED still blinks plausibly" rather than "waveform matches").**

Answer: Not yet.

9. **`main.rs.copy_no_queue`** — archive to `docs/archive/`, leave in place, or delete? **blocker for Step 19.**

Answer: move to docs/archive


Until items 2, 3, 4, 7, and 9 are answered (and 5 confirmed or overridden), the refactor pauses here per the plan's explicit rule: *If anything is ambiguous, stop and ask. Do not guess.*

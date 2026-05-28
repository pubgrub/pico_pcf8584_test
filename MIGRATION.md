# Refactor Migration Notes

Tracks the layered-architecture refactor of `pico_pcf8584_test`.

## Role tags legend

- **chip-internal** — behavior, state, and timing of a single IC. Lives in `src/chips/<name>.rs` (or `src/gates/`).
- **wiring** — declarative description of which chips/gates exist and how their pins connect to nets. Lives in `src/circuits.rs`.
- **engine** — event queue, scheduling, time advancement, dispatch to chip models. Lives in `src/simulator.rs`. Does **not** know how any chip works internally.
- **physical-IO** — real RP2040 GPIO: buttons, LEDs, external clocks, debug pins. Lives in `src/board.rs`.

`main.rs` is the composition root: it constructs `Board`, `Circuit`, `Simulator`, spawns Embassy tasks, and may subscribe to nets for debug/logging.

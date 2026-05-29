#![allow(dead_code)]

//! Physical RP2040 IO and the GPIO ↔ simulator bridge.
//!
//! The board owns the GPIO peripherals and exposes:
//! - `BoardInputs` — owns input pins; polled by `board_input_task` which
//!   pushes net-level events onto `BOARD_EVENTS`.
//! - `BoardOutputs` — owns output pins; driven by the main loop based on
//!   simulator net state.
//! - `BOARD_EVENTS` — the bridge channel from board → simulator. Capacity
//!   8 per MIGRATION.md Q5/Q7.

use defmt::info;
use embassy_rp::{
    Peri,
    gpio::{Input, Level, Output, Pull},
    peripherals,
};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::Timer;

use crate::circuits::{NET_ENABLE_FF_Q, NET_INIT, NET_STOP_NAND};
use crate::simulator::Simulator;
use crate::types::{LogicLevel, PinId};
use embassy_time::Instant;

/// One event from the board → simulator bridge: "net `net` should go to
/// `level` as soon as the simulator catches up." The simulator decides the
/// exact sim-time at which to schedule the change.
#[derive(Clone, Copy, Debug)]
pub struct BoardEvent {
    pub net: PinId,
    pub level: LogicLevel,
}

/// Channel capacity 8 — per MIGRATION.md Q5/Q7.
pub const BRIDGE_CHANNEL_CAPACITY: usize = 8;

/// Board → simulator bridge channel. `CriticalSectionRawMutex` is required
/// for sharing across Embassy tasks on Cortex-M.
pub static BOARD_EVENTS: Channel<
    CriticalSectionRawMutex,
    BoardEvent,
    BRIDGE_CHANNEL_CAPACITY,
> = Channel::new();

pub struct BoardInputs<'d> {
    button_a: Input<'d>,
    button_b: Input<'d>,
}

pub struct BoardOutputs<'d> {
    led: Output<'d>,
}

pub fn split_board<'d>(
    pin_25: Peri<'d, peripherals::PIN_25>,
    pin_26: Peri<'d, peripherals::PIN_26>,
    pin_27: Peri<'d, peripherals::PIN_27>,
) -> (BoardInputs<'d>, BoardOutputs<'d>) {
    let inputs = BoardInputs {
        button_a: Input::new(pin_26, Pull::Down),
        button_b: Input::new(pin_27, Pull::Down),
    };
    let outputs = BoardOutputs {
        led: Output::new(pin_25, Level::Low),
    };
    (inputs, outputs)
}

impl<'d> BoardInputs<'d> {
    #[inline]
    pub fn read_button_a(&self) -> bool {
        self.button_a.is_high()
    }

    #[inline]
    pub fn read_button_b(&self) -> bool {
        self.button_b.is_high()
    }
}

impl<'d> BoardOutputs<'d> {
    #[inline]
    pub fn set_led(&mut self, on: bool) {
        if on {
            self.led.set_high();
        } else {
            self.led.set_low();
        }
    }
}

/// Embassy task: polls board inputs and pushes net-level events onto
/// `BOARD_EVENTS`. Runs forever; never returns.
///
/// Translates physical button edges into simulator net events:
/// - Button A rising edge → `(NET_CLK, High)` followed by `(NET_CLK, Low)`
///   one event later (the simulator schedules them on consecutive sim-time
///   ticks).
/// - Button B level change → `(NET_RESET, new_level)`.
#[embassy_executor::task]
pub async fn board_input_task(inputs: BoardInputs<'static>) {
    let mut last_a = false;
    let mut last_b = false;
    let sender = BOARD_EVENTS.sender();

    loop {
        let a = inputs.read_button_a();
        let b = inputs.read_button_b();

        if a != last_a {
            sender
                .send(BoardEvent { net: NET_INIT, level: LogicLevel::from_bool(a) })
                .await;
        }
        last_a = a;

        if b != last_b {
            info!("Stop (Taster B) changed: {=bool}", b);
            sender
                .send(BoardEvent {
                    net: NET_STOP_NAND,
                    level: LogicLevel::from_bool(!b), // B gedrückt => LOW (löst active-LOW Clear aus)
                })
                .await;
        }
        last_b = b;

        Timer::after_millis(10).await;
    }
}

/// Embassy task: owns the `Simulator`, `BoardOutputs`, and the
/// `BOARD_EVENTS` receiver. Replaces the bespoke loop in `main.rs`.
///
/// On each 10 ms tick it (a) drains any pending board events into the
/// simulator, (b) advances sim-time to match wall-clock elapsed, (c)
/// mirrors `NET_Q0` to the heartbeat LED, and (d) logs 4017 state
/// transitions via `defmt`.
#[embassy_executor::task]
pub async fn simulator_task(
    mut sim: Simulator,
    mut outputs: BoardOutputs<'static>,
) {
    let receiver = BOARD_EVENTS.receiver();
    let start = Instant::now();
    let mut last_state: u8 = u8::MAX;

    loop {
        let elapsed_ms: u64 = start.elapsed().as_millis() as u64;
        let target_ns = sim.target_for_elapsed_ms(elapsed_ms);

        // Drain pending board events into the simulator at
        // strictly-monotonically-increasing sim-times so a CLK
        // high/low pulse pair stays ordered.
        let mut offset: u64 = 0;
        while let Ok(event) = receiver.try_receive() {
            if sim
                .schedule_abs(
                    target_ns.saturating_add(offset),
                    event.net,
                    event.level,
                )
                .is_err()
            {
                defmt::error!("schedule_abs for board event failed");
                panic!("schedule_abs failed");
            }
            offset += 1;
        }

        if sim.run_to_real_elapsed(elapsed_ms).is_err() {
            defmt::error!("Simulation fehlgeschlagen");
            panic!("run_to_real_elapsed failed");
        }

        let current_state = sim.pin(NET_ENABLE_FF_Q).as_bool();
        // last_state ist initital u8::MAX, das erste != matcht also direkt.
        if current_state != (last_state != 0) {
            info!("Enable Latch (HC74_1): {=bool}", current_state);
            last_state = if current_state { 1 } else { 0 };
        }

        outputs.set_led(current_state);

        Timer::after_millis(10).await;
    }
}

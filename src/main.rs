#![no_std]
#![no_main]

use defmt::{error, info};
use defmt_rtt as _;
use embassy_executor::Spawner;
use panic_probe as _;

mod types;
pub use types::{
    ChipId, Event, LogicLevel, MAX_CHIPS, MAX_EVENTS, MAX_FANOUT,
    MAX_GATE_INPUTS, MAX_PINS, PinId, PinState, SimError, TimeNs,
};

mod gates;
mod chips;
mod chip;

mod simulator;
use simulator::Simulator;

mod circuits;
use circuits::build_demo_circuit;

mod board;
use board::{board_input_task, simulator_task, split_board};

// Globaler statischer Speicherplatz für den riesigen Simulator.
// Dadurch wird der Stack der Tasks komplett geschont.
static mut SIMULATOR: Simulator = Simulator::new();

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    info!("Starte Logik-Simulator auf dem Pico");

    let (inputs, outputs) = split_board(
        p.PIN_25, p.PIN_27, p.PIN_26, p.PIN_16,
        p.PIN_20, p.PIN_19, p.PIN_18, p.PIN_13,
        p.PIN_12, p.PIN_11, p.PIN_10, p.PIN_9,
        p.PIN_21, p.PIN_8,  p.PIN_7,  p.PIN_6
    );

    // Sicheres Beziehen der exklusiven statischen Referenz (Edition 2024 konform ohne Warning)
    let sim = unsafe { &mut *core::ptr::addr_of_mut!(SIMULATOR) };

    if build_demo_circuit(sim).is_err() {
        error!("Aufbau der Demo-Schaltung fehlgeschlagen");
        panic!("build_demo_circuit failed");
    }

    match board_input_task(inputs) {
        Ok(token) => spawner.spawn(token),
        Err(_) => {
            error!("board_input_task spawn fehlgeschlagen");
            panic!("spawn board_input_task failed");
        }
    }

    match simulator_task(sim, outputs) {
        Ok(token) => spawner.spawn(token),
        Err(_) => {
            error!("simulator_task spawn fehlgeschlagen");
            panic!("spawn simulator_task failed");
        }
    }
}

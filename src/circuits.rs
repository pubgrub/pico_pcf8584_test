#![allow(dead_code)]

use crate::{
    chips::Hc4017,
    chips::hc4017::{HC4017_CLK_TO_COUT_NS, HC4017_CLK_TO_Q_NS, HC4017_RESET_TO_COUT_NS, HC4017_RESET_TO_Q_NS},
    simulator::Simulator,
    LogicLevel, PinId, SimError,
};

// GPIO-nahe Simulationspins
pub const PIN_CLK: PinId = 0;
pub const PIN_RESET: PinId = 1;

// 4017 interne / beobachtbare Pins
pub const PIN_4017_CKEN: PinId = 2;
pub const PIN_4017_MR: PinId = PIN_RESET;
pub const PIN_4017_COUT: PinId = 3;

pub const PIN_Q0: PinId = 4;
pub const PIN_Q1: PinId = 5;
pub const PIN_Q2: PinId = 6;
pub const PIN_Q3: PinId = 7;
pub const PIN_Q4: PinId = 8;
pub const PIN_Q5: PinId = 9;
pub const PIN_Q6: PinId = 10;
pub const PIN_Q7: PinId = 11;
pub const PIN_Q8: PinId = 12;
pub const PIN_Q9: PinId = 13;

// 1 ns Simulation = 100 ms Echtzeit
pub const REAL_MS_PER_SIM_NS: u64 = 1;

pub fn build_demo_circuit(sim: &mut Simulator) -> Result<(), SimError> {
    sim.set_pin_immediate(PIN_CLK, LogicLevel::Low)?;
    sim.set_pin_immediate(PIN_RESET, LogicLevel::Low)?;
    sim.set_pin_immediate(PIN_4017_CKEN, LogicLevel::Low)?;
    sim.set_pin_immediate(PIN_4017_COUT, LogicLevel::Low)?;

    for pin in [
        PIN_Q0, PIN_Q1, PIN_Q2, PIN_Q3, PIN_Q4,
        PIN_Q5, PIN_Q6, PIN_Q7, PIN_Q8, PIN_Q9,
    ] {
        sim.set_pin_immediate(pin, LogicLevel::Low)?;
    }

    sim.add_hc4017(Hc4017::new(
        PIN_CLK,
        PIN_4017_CKEN,
        PIN_4017_MR,
        PIN_4017_COUT,
        [
            PIN_Q0, PIN_Q1, PIN_Q2, PIN_Q3, PIN_Q4,
            PIN_Q5, PIN_Q6, PIN_Q7, PIN_Q8, PIN_Q9,
        ],
        HC4017_CLK_TO_Q_NS,
        HC4017_CLK_TO_COUT_NS,
        HC4017_RESET_TO_Q_NS,
        HC4017_RESET_TO_COUT_NS,
    ))?;

    sim.initialize_4017()?;
    sim.run_until(0)?;

    Ok(())
}

pub fn active_4017_state(sim: &Simulator) -> Option<u8> {
    let pins = [
        PIN_Q0, PIN_Q1, PIN_Q2, PIN_Q3, PIN_Q4,
        PIN_Q5, PIN_Q6, PIN_Q7, PIN_Q8, PIN_Q9,
    ];

    for (idx, pin) in pins.iter().enumerate() {
        if sim.pin(*pin) == LogicLevel::High {
            return Some(idx as u8);
        }
    }

    None
}
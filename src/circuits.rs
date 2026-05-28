#![allow(dead_code)]

use crate::{
    chips::Hc4017,
    chips::hc4017::{HC4017_CLK_TO_COUT_NS, HC4017_CLK_TO_Q_NS, HC4017_RESET_TO_COUT_NS, HC4017_RESET_TO_Q_NS},
    simulator::Simulator,
    LogicLevel, PinId, SimError,
};

// GPIO-nahe Simulationspins
pub const NET_CLK: PinId = 0;
pub const NET_RESET: PinId = 1;

// 4017 interne / beobachtbare Pins
pub const NET_4017_CKEN: PinId = 2;
pub const NET_4017_MR: PinId = NET_RESET;
pub const NET_4017_COUT: PinId = 3;

pub const NET_Q0: PinId = 4;
pub const NET_Q1: PinId = 5;
pub const NET_Q2: PinId = 6;
pub const NET_Q3: PinId = 7;
pub const NET_Q4: PinId = 8;
pub const NET_Q5: PinId = 9;
pub const NET_Q6: PinId = 10;
pub const NET_Q7: PinId = 11;
pub const NET_Q8: PinId = 12;
pub const NET_Q9: PinId = 13;

// 1 ns Simulation = 100 ms Echtzeit
pub const REAL_MS_PER_SIM_NS: u64 = 1;

pub fn build_demo_circuit(sim: &mut Simulator) -> Result<(), SimError> {
    sim.set_pin_immediate(NET_CLK, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_RESET, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_4017_CKEN, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_4017_COUT, LogicLevel::Low)?;

    for pin in [
        NET_Q0, NET_Q1, NET_Q2, NET_Q3, NET_Q4,
        NET_Q5, NET_Q6, NET_Q7, NET_Q8, NET_Q9,
    ] {
        sim.set_pin_immediate(pin, LogicLevel::Low)?;
    }

    sim.add_hc4017(Hc4017::new(
        NET_CLK,
        NET_4017_CKEN,
        NET_4017_MR,
        NET_4017_COUT,
        [
            NET_Q0, NET_Q1, NET_Q2, NET_Q3, NET_Q4,
            NET_Q5, NET_Q6, NET_Q7, NET_Q8, NET_Q9,
        ],
        HC4017_CLK_TO_Q_NS,
        HC4017_CLK_TO_COUT_NS,
        HC4017_RESET_TO_Q_NS,
        HC4017_RESET_TO_COUT_NS,
    ))?;

    sim.initialize_chips()?;
    sim.run_until(0)?;

    Ok(())
}

pub fn active_4017_state(sim: &Simulator) -> Option<u8> {
    let pins = [
        NET_Q0, NET_Q1, NET_Q2, NET_Q3, NET_Q4,
        NET_Q5, NET_Q6, NET_Q7, NET_Q8, NET_Q9,
    ];

    for (idx, pin) in pins.iter().enumerate() {
        if sim.pin(*pin) == LogicLevel::High {
            return Some(idx as u8);
        }
    }

    None
}
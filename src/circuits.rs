#![allow(dead_code)]

use crate::{
    gates::{Gate, GateKind},
    simulator::Simulator,
    LogicLevel, PinId, SimError,
};

pub const PIN_A: PinId = 0;
pub const PIN_B: PinId = 1;
pub const PIN_OR_OUT: PinId = 2;

// 1 ns Simulation = 100 ms Echtzeit
pub const REAL_MS_PER_SIM_NS: u64 = 100;

pub fn build_demo_circuit(sim: &mut Simulator) -> Result<(), SimError> {
    sim.add_gate(Gate::new2(GateKind::Or2, 10, PIN_A, PIN_B, PIN_OR_OUT))?;

    sim.set_pin_immediate(PIN_A, LogicLevel::Low)?;
    sim.set_pin_immediate(PIN_B, LogicLevel::Low)?;

    sim.initialize_combinational()?;

    Ok(())
}
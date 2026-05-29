#![allow(dead_code)]

use crate::chips::Hc74;
use crate::chips::hc74::{HC74_ASYNC_TO_Q_NS, HC74_CLK_TO_Q_NS};
use crate::gates::{Gate, GateKind, DELAY_AND2_NS, DELAY_NOT_NS, DELAY_OR2_NS};
use crate::simulator::Simulator;
use crate::{LogicLevel, PinId, SimError};

// Phase 1 Netz-Konstanten
pub const NET_GND: PinId = 0;
pub const NET_INIT: PinId = 1;
pub const NET_V_OUT: PinId = 2;
pub const NET_START_OR: PinId = 3;
pub const NET_START_INV_1: PinId = 4;
pub const NET_START_INV_2: PinId = 5;
pub const NET_START_INV_3: PinId = 6;
pub const NET_START_PULSE: PinId = 7;
pub const NET_HC74_1_PRE_N: PinId = 8;
pub const NET_STOP_NAND: PinId = 9; // Dient als CLR_N (Reset) für HC74_1
pub const NET_ENABLE_FF_Q: PinId = 10;
pub const NET_HC74_1_QN: PinId = 11;

// 1 ns Simulation = 100 ms Echtzeit
pub const REAL_MS_PER_SIM_NS: u64 = 1;

pub fn build_demo_circuit(sim: &mut Simulator) -> Result<(), SimError> {
    sim.set_time_scale(REAL_MS_PER_SIM_NS);

    // Initialpegel für feste Level und Eingänge
    sim.set_pin_immediate(NET_GND, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_INIT, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_V_OUT, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_STOP_NAND, LogicLevel::High)?; // Active-LOW Reset, default HIGH

    // Start-Frontend: ODER-Verknüpfung von Init und V_Out
    sim.add_chip(Gate::new2(
        GateKind::Or2,
        DELAY_OR2_NS,
        NET_INIT,
        NET_V_OUT,
        NET_START_OR,
    ))?;

    // Pulsformer: 3 Inverter in Reihe für eine definierte Verzögerung (3 * 15ns = 45ns)
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_START_OR,
        NET_START_INV_1,
    ))?;
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_START_INV_1,
        NET_START_INV_2,
    ))?;
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_START_INV_2,
        NET_START_INV_3,
    ))?;

    // Pulsformer: AND-Gatter kombiniert Ursprung und invertiert-verzögertes Signal zu Puls
    sim.add_chip(Gate::new2(
        GateKind::And2,
        DELAY_AND2_NS,
        NET_START_OR,
        NET_START_INV_3,
        NET_START_PULSE,
    ))?;

    // Inverter für das Set-Signal zum /PRE Eingang des Flip-Flops
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_START_PULSE,
        NET_HC74_1_PRE_N,
    ))?;

    // Start-/Freigabelatch (HC74_1)
    sim.add_chip(Hc74::new(
        NET_GND,          // D (in Phase 1 irrelevant, deshalb auf GND)
        NET_GND,          // CLK (in Phase 1 irrelevant, deshalb auf GND)
        NET_HC74_1_PRE_N, // Asynchrones Latch-Setzen (/PRE aktiv bei LOW)
        NET_STOP_NAND,    // Asynchrones Latch-Reset (/CLR aktiv bei LOW)
        NET_ENABLE_FF_Q,  // Q-Ausgang = enable_ff_q
        NET_HC74_1_QN,    // /Q-Ausgang (nicht weiter verwendet)
        HC74_CLK_TO_Q_NS,
        HC74_ASYNC_TO_Q_NS,
    ))?;

    sim.initialize_chips()?;
    sim.run_until(0)?;

    Ok(())
}

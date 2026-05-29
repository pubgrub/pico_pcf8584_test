#![allow(dead_code)]

use crate::chips::Hc74;
use crate::chips::hc74::{HC74_ASYNC_TO_Q_NS, HC74_CLK_TO_Q_NS};
use crate::gates::{Gate, GateKind, DELAY_AND2_NS, DELAY_NAND2_NS, DELAY_NOT_NS, DELAY_OR2_NS};
use crate::simulator::Simulator;
use crate::{LogicLevel, PinId, SimError};

// Phase 1 & 2 Netz-Konstanten
pub const NET_GND: PinId = 0;
pub const NET_VCC: PinId = 1;
pub const NET_INIT: PinId = 2;
pub const NET_V_OUT: PinId = 3;
pub const NET_START_OR: PinId = 4;
pub const NET_START_INV_1: PinId = 5;
pub const NET_START_INV_2: PinId = 6;
pub const NET_START_INV_3: PinId = 7;
pub const NET_START_PULSE: PinId = 8;
pub const NET_HC74_1_PRE_N: PinId = 9;
pub const NET_STOP_NAND: PinId = 10; // Dient als CLR_N (Reset) für HC74_1
pub const NET_ENABLE_FF_Q: PinId = 11;
pub const NET_HC74_1_QN: PinId = 12;

pub const NET_CLK: PinId = 13;
pub const NET_HC74_2_QN: PinId = 14;
pub const NET_SYNC_ENABLE: PinId = 15;
pub const NET_HC4017_CKEN: PinId = 16;
pub const NET_HC4017_MR: PinId = 17;
pub const NET_CQ0: PinId = 18;
pub const NET_CQ1: PinId = 19;
pub const NET_CQ2: PinId = 20;
pub const NET_CQ3: PinId = 21;
pub const NET_CQ4: PinId = 22;
pub const NET_CQ5: PinId = 23;
pub const NET_CQ6: PinId = 24;
pub const NET_CQ7: PinId = 25;
pub const NET_CQ8: PinId = 26;
pub const NET_CQ9: PinId = 27;
pub const NET_HC4017_COUT: PinId = 28;
pub const NET_CLK_INV: PinId = 29;

// Phase 3 Netz-Konstanten
pub const NET_WR_AND: PinId = 30;
pub const NET_PCF_PIN: PinId = 31;
pub const NET_BIT9: PinId = 32;
pub const NET_PIN_NAND_OUT: PinId = 33;
pub const NET_PIN_OK_AND: PinId = 34;
pub const NET_INC_OK_PART: PinId = 35;
pub const NET_INC_OK: PinId = 36;
pub const NET_HC393_CLK: PinId = 37;
pub const NET_A0: PinId = 38;
pub const NET_A1: PinId = 39;
pub const NET_A2: PinId = 40;
pub const NET_A3: PinId = 41;

// 1 ns Simulation = 10 ms Echtzeit (entspricht 10 MHz Takt bei 1 s Echzeit-Periode)
pub const REAL_MS_PER_SIM_NS: u64 = 1;

pub fn build_demo_circuit(sim: &mut Simulator) -> Result<(), SimError> {
    sim.set_time_scale(REAL_MS_PER_SIM_NS);

    // Initialpegel für feste Level und Eingänge
    sim.set_pin_immediate(NET_GND, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_VCC, LogicLevel::High)?;
    sim.set_pin_immediate(NET_INIT, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_V_OUT, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_STOP_NAND, LogicLevel::High)?; // Active-LOW Reset, default HIGH
    sim.set_pin_immediate(NET_CLK, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_CLK_INV, LogicLevel::High)?; // CLK ist initial LOW

    // Test-Dummys für Phase 3
    sim.set_pin_immediate(NET_PCF_PIN, LogicLevel::High)?; // Taster B ungedrückt = PCF Busy
    sim.set_pin_immediate(NET_BIT9, LogicLevel::High)?;    // Bedingung: Warte auf PIN_OK = immer aktiv für Demo

    // Ruhezustände der internen Gatter-Netze setzen, um Startup-Glitch zu verhindern
    sim.set_pin_immediate(NET_START_OR, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_START_INV_1, LogicLevel::High)?;
    sim.set_pin_immediate(NET_START_INV_2, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_START_INV_3, LogicLevel::High)?;
    sim.set_pin_immediate(NET_START_PULSE, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_HC74_1_PRE_N, LogicLevel::High)?;
    sim.set_pin_immediate(NET_ENABLE_FF_Q, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_HC4017_CKEN, LogicLevel::High)?; // CKEN ist active-LOW, beim Start also inaktiv
    
    // Ruhezustände Phase 3
    sim.set_pin_immediate(NET_WR_AND, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_PIN_NAND_OUT, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_PIN_OK_AND, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_INC_OK_PART, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_INC_OK, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_HC393_CLK, LogicLevel::High)?; // Weil CQ2 initial = Low
    sim.set_pin_immediate(NET_A0, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_A1, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_A2, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_A3, LogicLevel::Low)?;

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

    use crate::chips::hc4017::{HC4017_CLK_TO_Q_NS, HC4017_CLK_TO_COUT_NS, HC4017_RESET_TO_Q_NS, HC4017_RESET_TO_COUT_NS};
    use crate::chips::Hc4017;

    // Start-/Freigabelatch (HC74_1)
    sim.add_chip(Hc74::new(
        NET_GND,          // D irrelevant, auf GND
        NET_GND,          // CLK irrelevant, auf GND
        NET_HC74_1_PRE_N, // Asynchrones Latch-Setzen (/PRE aktiv bei LOW)
        NET_STOP_NAND,    // Asynchrones Latch-Reset (/CLR aktiv bei LOW)
        NET_ENABLE_FF_Q,  // Q-Ausgang = enable_ff_q
        NET_HC74_1_QN,    // /Q-Ausgang (nicht verwendet)
        HC74_CLK_TO_Q_NS,
        HC74_ASYNC_TO_Q_NS,
    ))?;

    // Inverter für das Latch-basierte Clock-Gating
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_CLK,
        NET_CLK_INV,
    ))?;

    // Synchronisations-Latch (HC74_2)
    sim.add_chip(Hc74::new(
        NET_ENABLE_FF_Q,  // D
        NET_CLK_INV,      // CLK (Invertierter Systemtakt! Schaltet bei fallender Flanke von CLK)
        NET_VCC,          // PRE_N fest auf HIGH
        NET_VCC,          // CLR_N fest auf HIGH
        NET_SYNC_ENABLE,  // Q-Ausgang
        NET_HC74_2_QN,    // /Q-Ausgang (nicht verwendet)
        HC74_CLK_TO_Q_NS,
        HC74_ASYNC_TO_Q_NS,
    ))?;

    // Taktfreigabe: Clock Enable (CKEN) für den HC4017 (Active LOW)
    // Wenn SYNC_ENABLE und INC_OK High sind, wird CKEN Low (Takt-Freigabe erteilt).
    sim.add_chip(Gate::new2(
        GateKind::Nand2,
        DELAY_NAND2_NS,
        NET_SYNC_ENABLE,
        NET_INC_OK,
        NET_HC4017_CKEN,
    ))?;

    // HC4017 Reset-Gatter (OR aus start_pulse und Phase 4 / CQ3)
    sim.add_chip(Gate::new2(
        GateKind::Or2,
        DELAY_OR2_NS,
        NET_CQ3,
        NET_START_PULSE,
        NET_HC4017_MR,
    ))?;

    // Sequenzer (HC4017)
    sim.add_chip(Hc4017::new(
        NET_CLK,           // CLK (direkt am ungestörten Systemtakt)
        NET_HC4017_CKEN,   // CKEN (NAND-Logik-Gatter steuert Freigabe)
        NET_HC4017_MR,     // MR (Master Reset)
        NET_HC4017_COUT,   // COUT (nicht verwendet)
        [
            NET_CQ0, NET_CQ1, NET_CQ2, NET_CQ3, NET_CQ4, 
            NET_CQ5, NET_CQ6, NET_CQ7, NET_CQ8, NET_CQ9
        ],
        HC4017_CLK_TO_Q_NS,
        HC4017_CLK_TO_COUT_NS,
        HC4017_RESET_TO_Q_NS,
        HC4017_RESET_TO_COUT_NS,
    ))?;

    // --- Phase 3: Ablaufsteuerung und Zähler ---

    // WR_AND = CQ0 AND sync_enable
    sim.add_chip(Gate::new2(
        GateKind::And2,
        DELAY_AND2_NS,
        NET_CQ0,
        NET_SYNC_ENABLE,
        NET_WR_AND,
    ))?;

    // PIN_NAND = NAND(PCF_PIN, BIT9)
    sim.add_chip(Gate::new2(
        GateKind::Nand2,
        DELAY_NAND2_NS,
        NET_PCF_PIN,
        NET_BIT9,
        NET_PIN_NAND_OUT,
    ))?;

    // PIN_OK_AND = AND(CQ1, PIN_NAND_OUT)
    sim.add_chip(Gate::new2(
        GateKind::And2,
        DELAY_AND2_NS,
        NET_CQ1,
        NET_PIN_NAND_OUT,
        NET_PIN_OK_AND,
    ))?;

    // INC_OK Logik (Oder-Kette aus: WR_AND, PIN_OK_AND, CQ2)
    sim.add_chip(Gate::new2(
        GateKind::Or2,
        DELAY_OR2_NS,
        NET_WR_AND,
        NET_PIN_OK_AND,
        NET_INC_OK_PART,
    ))?;
    sim.add_chip(Gate::new2(
        GateKind::Or2,
        DELAY_OR2_NS,
        NET_INC_OK_PART,
        NET_CQ2,
        NET_INC_OK,
    ))?;

    // Zähler HC393
    use crate::chips::hc393::{HC393_CLK_TO_Q0_NS, HC393_RIPPLE_STAGE_NS};
    use crate::chips::Hc393Section;

    // Inverter vor INC-Eingang: Zählt am Anfang von CQ2 (bei fallender Flanke durch den Inverter)
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_CQ2,
        NET_HC393_CLK,
    ))?;

    sim.add_chip(Hc393Section::new(
        NET_HC393_CLK,      // CLK
        NET_START_PULSE,    // Master Reset durch Startpuls
        NET_A0, NET_A1, NET_A2, NET_A3, 
        HC393_CLK_TO_Q0_NS, HC393_RIPPLE_STAGE_NS,
    ))?;

    sim.initialize_chips()?;
    sim.run_until(0)?;

    Ok(())
}

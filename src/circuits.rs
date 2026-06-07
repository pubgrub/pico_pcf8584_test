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
pub const NET_PIN_NAND_OUT: PinId = 33;
pub const NET_PIN_OK_AND: PinId = 34;
pub const NET_INC_OK_PART: PinId = 35;
pub const NET_INC_OK: PinId = 36;
pub const NET_HC393_CLK: PinId = 37;
pub const NET_A0: PinId = 38;
pub const NET_A1: PinId = 39;
pub const NET_A2: PinId = 40;
pub const NET_A3: PinId = 41;
pub const NET_A4: PinId = 94;
pub const NET_A5: PinId = 95;
pub const NET_A6: PinId = 96;
pub const NET_A7: PinId = 97;

// Neue Netze für den gespaltenen Adress-Zähler (16-Wörter Block)
pub const NET_C4: PinId = 98;
pub const NET_C5: PinId = 99;
pub const NET_C6: PinId = 100;
pub const NET_C7: PinId = 101;
pub const NET_F4: PinId = 102;
pub const NET_F5: PinId = 103;
pub const NET_F6: PinId = 104;
pub const NET_F7: PinId = 105;
pub const NET_FRAME_CLK: PinId = 106;

// Phase 4 Daten-Netze
pub const NET_ROM_D: [PinId; 16] = [42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57];
pub const NET_RAM_D: [PinId; 16] = [58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73];
pub const NET_MUX_Y: [PinId; 16] = [74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89];

pub const NET_BIT9: PinId = NET_MUX_Y[9];
pub const NET_BIT15: PinId = NET_MUX_Y[15];

pub const NET_PCF_WR_N: PinId = 90;
pub const NET_PCF_RESET_N: PinId = 91;
pub const NET_MUX_SELECT: PinId = 92;
pub const NET_HC74_3_QN: PinId = 93;

// 1 ns Simulation = 10 ms Echtzeit (entspricht 10 MHz Takt bei 1 s Echzeit-Periode)
pub const REAL_MS_PER_SIM_NS: u64 = 1;

pub fn build_demo_circuit(sim: &mut Simulator) -> Result<(), SimError> {
    sim.set_time_scale(REAL_MS_PER_SIM_NS);

    // Initialpegel für feste Level und Eingänge
    sim.set_pin_immediate(NET_GND, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_VCC, LogicLevel::High)?;
    sim.set_pin_immediate(NET_INIT, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_V_OUT, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_CLK, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_CLK_INV, LogicLevel::High)?; // CLK ist initial LOW

    // Test-Dummys für Phase 3/4
    sim.set_pin_immediate(NET_PCF_PIN, LogicLevel::High)?; // Taster B ungedrückt = PCF Busy
    // NET_BIT9 und NET_STOP_NAND (früher Dummys) werden jetzt von echter Logik / Mux getrieben!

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
    sim.set_pin_immediate(NET_A4, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_A5, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_A6, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_A7, LogicLevel::Low)?;
    
    sim.set_pin_immediate(NET_C4, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_C5, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_C6, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_C7, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_F4, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_F5, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_F6, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_F7, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_FRAME_CLK, LogicLevel::Low)?;
    sim.set_pin_immediate(NET_PCF_WR_N, LogicLevel::High)?; // invertiertes WR_AND
    sim.set_pin_immediate(NET_PCF_RESET_N, LogicLevel::High)?; // Dauerhaft HIGH (Software-POR in board.rs)
    sim.set_pin_immediate(NET_MUX_SELECT, LogicLevel::Low)?;

    // Start-Frontend: ODER-Verknüpfung von Init und V_Out
    // Hardware: 1/4 von 74HC32 (Quad 2-Input OR)
    sim.add_chip(Gate::new2(
        GateKind::Or2,
        DELAY_OR2_NS,
        NET_INIT,
        NET_V_OUT,
        NET_START_OR,
    ))?;

    // Pulsformer: 3 Inverter in Reihe für eine definierte Verzögerung (3 * 15ns = 45ns)
    // Hardware: 3/6 von 74HC04 (Hex Inverter)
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
    // Hardware: 1/4 von 74HC08 (Quad 2-Input AND)
    sim.add_chip(Gate::new2(
        GateKind::And2,
        DELAY_AND2_NS,
        NET_START_OR,
        NET_START_INV_3,
        NET_START_PULSE,
    ))?;

    // Inverter für das Set-Signal zum /PRE Eingang des Flip-Flops
    // Hardware: 1/6 von 74HC04 (Hex Inverter) - Wandelt positiven in Active-LOW Puls
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_START_PULSE,
        NET_HC74_1_PRE_N,
    ))?;

    use crate::chips::hc4017::{HC4017_CLK_TO_Q_NS, HC4017_CLK_TO_COUT_NS, HC4017_RESET_TO_Q_NS, HC4017_RESET_TO_COUT_NS};
    use crate::chips::Hc4017;

    // Start-/Freigabelatch (HC74_1)
    // Hardware: 1/2 von 74HC74 (Dual D-Type Flip-Flop)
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
    // Hardware: 1/6 von 74HC04 (Hex Inverter) - Verhindert Race Conditions
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_CLK,
        NET_CLK_INV,
    ))?;

    // Synchronisations-Latch (HC74_2)
    // Hardware: 1/2 von 74HC74 (Dual D-Type Flip-Flop)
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

    // MUX-Quellen-Speicher (HC74_3)
    // Hardware: 1/2 von 74HC74 (Achtung: Erfordert physisch einen ZWEITEN IC auf dem Steckbrett)
    // Speichert den Zustand von NET_INIT in dem Moment, in dem ein Taster (NET_START_OR) gedrückt wird
    sim.add_chip(Hc74::new(
        NET_INIT,         // D
        NET_START_OR,     // CLK (Die steigende Flanke beim Drücken triggert den Latch)
        NET_VCC,          // PRE_N fest auf HIGH
        NET_VCC,          // CLR_N fest auf HIGH
        NET_MUX_SELECT,   // Q-Ausgang -> Geht an die Multiplexer
        NET_HC74_3_QN,    // /Q-Ausgang (nicht verwendet)
        HC74_CLK_TO_Q_NS,
        HC74_ASYNC_TO_Q_NS,
    ))?;

    // Taktfreigabe: Clock Enable (CKEN) für den HC4017 (Active LOW)
    // Hardware: 1/4 von 74HC00 (Quad 2-Input NAND)
    // Wenn SYNC_ENABLE und INC_OK High sind, wird CKEN Low (Takt-Freigabe erteilt).
    sim.add_chip(Gate::new2(
        GateKind::Nand2,
        DELAY_NAND2_NS,
        NET_SYNC_ENABLE,
        NET_INC_OK,
        NET_HC4017_CKEN,
    ))?;

    // HC4017 Reset-Gatter (OR aus start_pulse und Phase 4 / CQ3)
    // Hardware: 1/4 von 74HC32 (Quad 2-Input OR)
    sim.add_chip(Gate::new2(
        GateKind::Or2,
        DELAY_OR2_NS,
        NET_CQ3,
        NET_START_PULSE,
        NET_HC4017_MR,
    ))?;

    // Sequenzer (HC4017)
    // Hardware: 1x 74HC4017 (Decade Counter/Divider)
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
    // Hardware: 1/4 von 74HC08 (Quad 2-Input AND)
    sim.add_chip(Gate::new2(
        GateKind::And2,
        DELAY_AND2_NS,
        NET_CQ0,
        NET_SYNC_ENABLE,
        NET_WR_AND,
    ))?;

    // PIN_NAND = NAND(PCF_PIN, BIT9)
    // Hardware: 1/4 von 74HC00 (Quad 2-Input NAND)
    sim.add_chip(Gate::new2(
        GateKind::Nand2,
        DELAY_NAND2_NS,
        NET_PCF_PIN,
        NET_BIT9,
        NET_PIN_NAND_OUT,
    ))?;

    // PIN_OK_AND = AND(CQ1, PIN_NAND_OUT)
    // Hardware: 1/4 von 74HC08 (Quad 2-Input AND)
    sim.add_chip(Gate::new2(
        GateKind::And2,
        DELAY_AND2_NS,
        NET_CQ1,
        NET_PIN_NAND_OUT,
        NET_PIN_OK_AND,
    ))?;

    // INC_OK Logik (Oder-Kette aus: WR_AND, PIN_OK_AND, CQ2)
    // Hardware: 2/4 von 74HC32 (Quad 2-Input OR)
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
    // Hardware: 1/6 von 74HC04 (Hex Inverter)
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_CQ2,
        NET_HC393_CLK,
    ))?;

    // Bank 1 (Sub-Zähler): Zählt von 0 bis 15 (Für den 16-Wörter-Block)
    // Hardware: 1/2 von 74HC393 (Dual 4-Bit Binary Counter)
    sim.add_chip(Hc393Section::new(
        NET_HC393_CLK,      // CLK
        NET_START_PULSE,    // Master Reset durch Startpuls
        NET_A0, NET_A1, NET_A2, NET_A3, 
        HC393_CLK_TO_Q0_NS, HC393_RIPPLE_STAGE_NS,
    ))?;

    // Bank 2 (Kaskade für ROM): Wird bei fallender Flanke von A3 (Überlauf) weitergeschaltet
    // Hardware: 1/2 von 74HC393 (Zweite Hälfte des selben Chips)
    sim.add_chip(Hc393Section::new(
        NET_A3,             // CLK (Ripple von der ersten Stufe Bank 1)
        NET_START_PULSE,    // Master Reset durch Startpuls
        NET_C4, NET_C5, NET_C6, NET_C7, 
        HC393_CLK_TO_Q0_NS, HC393_RIPPLE_STAGE_NS,
    ))?;

    // [SIMULATION ONLY] Self-Timed Frame Clock für das RAM
    // Hardware-Bemerkung: Lässt sich bei Bedarf mit einem ODER/UND Netz
    // aufbauen, aber normal rotiert hier ein Controller die Register.
    // Taktet den Frame-Zähler bei der fallenden Flanke von ENABLE_FF_Q (Maschine stoppt),
    // aber NUR, wenn wir im RAM-Modus sind (HC74_3_QN ist HIGH).
    sim.add_chip(Gate::new2(
        GateKind::And2,
        DELAY_AND2_NS,
        NET_ENABLE_FF_Q,
        NET_HC74_3_QN,
        NET_FRAME_CLK,
    ))?;

    // [SIMULATION ONLY] Bank 3 (Frame-Rotations-Zähler für RAM)
    // Hardware-Bemerkung: Bräuchte physisch einen DRITTEN Zähler-Chip auf der Platine.
    sim.add_chip(Hc393Section::new(
        NET_FRAME_CLK,      // CLK (fällt ab, sobald das EOR-Flag die Maschine stoppt)
        NET_INIT,           // Reset, wenn die ROM Init-Sequenz gespielt wird!
        NET_F4, NET_F5, NET_F6, NET_F7, 
        HC393_CLK_TO_Q0_NS, HC393_RIPPLE_STAGE_NS,
    ))?;

    // [SIMULATION ONLY] MUX für Adress-Bits A4, A5, A6, A7 (Trennung RAM/ROM Counter)
    // Hardware-Bemerkung: ZUSÄTZLICHER 74HC157 Multiplexer auf Breadboard nötig.
    sim.add_chip(Hc157::new(
        NET_GND, // Enable_N low
        NET_MUX_SELECT, // Select (HIGH -> Rom, LOW -> Ram)
        [NET_F4, NET_F5, NET_F6, NET_F7], // A = MUX_SELECT LOW (RAM Frame Counter)
        [NET_C4, NET_C5, NET_C6, NET_C7], // B = MUX_SELECT HIGH (ROM Kaskade)
        [NET_A4, NET_A5, NET_A6, NET_A7],
        HC157_DATA_TO_Y_NS,
        HC157_ENABLE_TO_Y_NS,
        HC157_SELECT_TO_Y_NS,
    ))?;

    // --- Phase 4: Speicher und Multiplexer ---

    use crate::chips::{At28c256, Hm62256, Hc157};
    use crate::chips::{AT28C256_T_ACC_NS, HM62256_T_AA_NS, HM62256_T_WP_NS};
    use crate::chips::hc157::{HC157_DATA_TO_Y_NS, HC157_ENABLE_TO_Y_NS, HC157_SELECT_TO_Y_NS};

    const fn encode_word(data: u8, a0: bool, pin_needed: bool, eor: bool) -> u16 {
        (data as u16)
            | ((a0 as u16) << 8)
            | ((pin_needed as u16) << 9)
            | ((eor as u16) << 15)
    }

    // Echte PCF8584 + VK16K33 Initialisierungssequenz für das ROM
    pub static TEST_ROM_DATA: [u16; 256] = {
        let mut rom = [0; 256];
        let mut i = 0;

        // PCF8584 Eigen-Initialisierung
        rom[i] = encode_word(0x80, true, false, false); i += 1;
        rom[i] = encode_word(0x14, false, false, false); i += 1;
        rom[i] = encode_word(0xA0, true, false, false); i += 1;
        rom[i] = encode_word(0x1C, false, false, false); i += 1;
        rom[i] = encode_word(0xC9, true, false, false); i += 1;

        // --- VK16K33 Modul 0 (I2C-Write-Adresse: 0xE0) ---
        // Befehl: Oscillator ON (0x21)
        rom[i] = encode_word(0xE0, false, false, false); i += 1; 
        rom[i] = encode_word(0xCD, true, true, false); i += 1;   
        rom[i] = encode_word(0x21, false, true, false); i += 1;  
        rom[i] = encode_word(0xCB, true, false, false); i += 1;  

        // Display-RAM leeren (Blitz-Clear mit Auto-Increment: 1 Pointer, 8x Data 0x00 für 4 Ziffern)
        rom[i] = encode_word(0xE0, false, false, false); i += 1; 
        rom[i] = encode_word(0xCD, true, true, false); i += 1;  
        rom[i] = encode_word(0x00, false, true, false); i += 1; // Speicherpointer auf Beginn (0x00)
        let mut j = 0;
        while j < 8 {
            rom[i] = encode_word(0x00, false, true, false); i += 1; // 8x 0x00 für die 4 echten Display-Segmente
            j += 1;
        }
        rom[i] = encode_word(0xCB, true, false, false); i += 1; // STOP

        // Befehl: Helligkeit / Dimming (0xE8)
        rom[i] = encode_word(0xE0, false, false, false); i += 1; 
        rom[i] = encode_word(0xCD, true, true, false); i += 1;   
        rom[i] = encode_word(0xE8, false, true, false); i += 1;  
        rom[i] = encode_word(0xCB, true, false, false); i += 1;  

        // Befehl: Display ON, Blinken aus (0x81)
        rom[i] = encode_word(0xE0, false, false, false); i += 1; 
        rom[i] = encode_word(0xCD, true, true, false); i += 1;   
        rom[i] = encode_word(0x81, false, true, false); i += 1;  
        rom[i] = encode_word(0xCB, true, false, true);   // STOP + EOR (Maschine stoppt!)

        // Gesamtgröße ROM liegt hiermit bei 5(PCF) + 4(OSC) + 19(CLEAR) + 4(DIM) + 4(ON) = 36 Wörter. Passt perfekt.

        rom
    };

    // Echtes Video-Out Dummy-Bild für das RAM: Blockweises Rotieren durch 4 Frames (16-Wörter-Blöcke)
    pub const TEST_RAM_DATA: [u16; 256] = {
        let mut ram = [0; 256];
        // 14-Segment Hex-Codes für 1..4, 5..8, A..D, a..d
        let chars: [u16; 16] = [
            0x0006, 0x00DB, 0x008F, 0x00E6, // 1, 2, 3, 4
            0x00ED, 0x00FD, 0x0007, 0x00FF, // 5, 6, 7, 8
            0x00F7, 0x128F, 0x0039, 0x120F, // A, B, C, D
            0x1058, 0x207C, 0x00D8, 0x005E, // a, b, c, d
        ];
        let mut block = 0;
        while block < 16 { // Nutze alle 16 Blöcke des 4-Bit-Zählers aus, kachel die 4 Bilder!
            let base = block * 16;
            let display_frame = block % 4; // wiederhole die 4 Frames reihum

            ram[base + 0] = encode_word(0xE0, false, false, false); // S0 = Ziel-Slave-Adresse (Modul 0)
            ram[base + 1] = encode_word(0xCD, true, true, false);   // S1 = START. Wait!
            ram[base + 2] = encode_word(0x00, false, true, false);  // S0 = RAM Pointer immer auf 0x00. Wait!
            
            // Alle 4 Ziffern = 8 Datenbytes (mit Auto-Increment in einem I2C-Rutsch schreiben)
            let mut c = 0;
            while c < 4 {
                let data = chars[display_frame * 4 + c];
                ram[base + 3 + c * 2] = encode_word((data & 0xFF) as u8, false, true, false); // Data Low
                ram[base + 4 + c * 2] = encode_word((data >> 8) as u8, false, true, false);   // Data High
                c += 1;
            }
            
            // base + 3 bis base + 10 sind jetzt mit Daten belegt. Das letzte Daten-Byte löst den EOR aus.
            ram[base + 11] = encode_word(0xCB, true, false, true);   // S1 = STOP + EOR (Maschine stoppt)
            // Wörter 12 bis 15 bleiben im Block leer.
            
            block += 1;
        }
        ram
    };

    sim.add_chip(At28c256::new(
        [NET_A0, NET_A1, NET_A2, NET_A3, NET_A4, NET_A5, NET_A6, NET_A7],
        NET_ROM_D,
        NET_GND, // CS_N aktiv
        NET_GND, // OE_N aktiv
        &TEST_ROM_DATA,
        AT28C256_T_ACC_NS,
    ))?;

    sim.add_chip(Hm62256::new(
        [NET_A0, NET_A1, NET_A2, NET_A3, NET_A4, NET_A5, NET_A6, NET_A7],
        NET_RAM_D,
        NET_GND, // CS_N aktiv
        NET_GND, // OE_N aktiv
        NET_VCC, // WE_N hoch (Write deaktiviert)
        TEST_RAM_DATA,
        HM62256_T_AA_NS,
        HM62256_T_WP_NS,
    ))?;

    // 4 Stück 4-Bit-Multiplexer kaskadieren, um die vollen 16 Bit durchzuschalten
    // Hardware: 4x 74HC157 (Quad 2-Input Multiplexer)
    for i in 0..4 {
        sim.add_chip(Hc157::new(
            NET_GND, // Enable_N low
            NET_MUX_SELECT, // Select (Gespeichertes Init=HIGH -> Rom, LOW -> Ram)
            [NET_RAM_D[i*4], NET_RAM_D[i*4+1], NET_RAM_D[i*4+2], NET_RAM_D[i*4+3]], // A = Init LOW
            [NET_ROM_D[i*4], NET_ROM_D[i*4+1], NET_ROM_D[i*4+2], NET_ROM_D[i*4+3]], // B = Init HIGH
            [NET_MUX_Y[i*4], NET_MUX_Y[i*4+1], NET_MUX_Y[i*4+2], NET_MUX_Y[i*4+3]],
            HC157_DATA_TO_Y_NS,
            HC157_ENABLE_TO_Y_NS,
            HC157_SELECT_TO_Y_NS,
        ))?;
    }

    // STOP-Bedingung
    // STOP_NAND = NAND(WR_AND, BIT15)
    // Hardware: 1/4 von 74HC00 (Quad 2-Input NAND)
    sim.add_chip(Gate::new2(
        GateKind::Nand2,
        DELAY_NAND2_NS,
        NET_WR_AND,
        NET_BIT15,
        NET_STOP_NAND,
    ))?;

    // PCF8584 /WR Invertierung (Active-LOW)
    // Hardware: 1/6 von 74HC04 (Hex Inverter)
    sim.add_chip(Gate::new1(
        GateKind::Not,
        DELAY_NOT_NS,
        NET_WR_AND,
        NET_PCF_WR_N,
    ))?;

    // PCF_RESET_N wird nun als Software-POR out-of-band in board.rs erledigt!
    // Der Simulations-Pin NET_PCF_RESET_N bleibt dauerhaft auf HIGH.

    sim.initialize_chips()?;
    sim.run_until(0)?;

    Ok(())
}

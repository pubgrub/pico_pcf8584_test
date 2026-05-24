#![allow(dead_code)]

use crate::TimeNs;

// ============================================================
// Zentrale Timing-Konstanten für die Simulation
// Annahme: typische 74HC-Werte bei ca. 5 V
// ============================================================

// ---------- Allgemeine Gatter ----------
pub const DELAY_WIRE_NS: TimeNs = 1;
pub const DELAY_NOT_NS: TimeNs = 8;
pub const DELAY_AND2_NS: TimeNs = 10;
pub const DELAY_OR2_NS: TimeNs = 10;
pub const DELAY_NAND2_NS: TimeNs = 10;
pub const DELAY_NAND4_NS: TimeNs = 10;
pub const DELAY_NOR2_NS: TimeNs = 10;
pub const DELAY_XOR2_NS: TimeNs = 12;

// ---------- 74HC74 ----------
pub const HC74_CLK_TO_Q_NS: TimeNs = 14;
pub const HC74_PRE_TO_Q_NS: TimeNs = 15;
pub const HC74_CLR_TO_Q_NS: TimeNs = 16;
pub const HC74_ASYNC_TO_Q_NS: TimeNs = 16;
pub const HC74_MIN_CLOCK_PULSE_NS: TimeNs = 20;
pub const HC74_MIN_ASYNC_PULSE_NS: TimeNs = 20;
pub const HC74_SETUP_D_TO_CLK_NS: TimeNs = 15;
pub const HC74_HOLD_D_TO_CLK_NS: TimeNs = 3;
pub const HC74_RECOVERY_ASYNC_TO_CLK_NS: TimeNs = 8;

// ---------- 74HC393 ----------
pub const HC393_CLK_TO_Q0_NS: TimeNs = 12;
pub const HC393_RIPPLE_STAGE_NS: TimeNs = 12;
pub const HC393_RESET_TO_Q_NS: TimeNs = 11;
pub const HC393_MIN_CLOCK_PULSE_NS: TimeNs = 16;
pub const HC393_MIN_RESET_PULSE_NS: TimeNs = 16;
pub const HC393_RECOVERY_RESET_TO_CLK_NS: TimeNs = 9;

// ---------- ROM ----------
pub const ROM_T_ACC_NS: TimeNs = 100;
pub const ROM_T_OE_NS: TimeNs = 100;

// ---------- RAM ----------
pub const RAM_T_ACC_NS: TimeNs = 100;
pub const RAM_T_OE_NS: TimeNs = 100;
pub const RAM_T_WE_NS: TimeNs = 100;
pub const RAM_T_WRITE_DONE_NS: TimeNs = 100;

// ---------- Allgemeine Defaults ----------
pub const HC_DEFAULT_FAST_GATE_NS: TimeNs = 8;
pub const HC_DEFAULT_STD_GATE_NS: TimeNs = 10;
pub const HC_DEFAULT_SLOW_GATE_NS: TimeNs = 15;
pub const HC_DEFAULT_SEQ_NS: TimeNs = 16;
pub const MEMORY_DEFAULT_ACC_NS: TimeNs = 100;

// ---------- 74HC4017 ----------
pub const HC4017_CLK_TO_Q_NS: TimeNs = 25;
pub const HC4017_CLK_TO_COUT_NS: TimeNs = 25;
pub const HC4017_RESET_TO_Q_NS: TimeNs = 25;
pub const HC4017_RESET_TO_COUT_NS: TimeNs = 25;
pub const HC4017_MIN_CLOCK_PULSE_NS: TimeNs = 15;
pub const HC4017_MIN_RESET_PULSE_NS: TimeNs = 15;
pub const HC4017_CKEN_SETUP_NS: TimeNs = 10;
pub const HC4017_CKEN_HOLD_NS: TimeNs = 15;
pub const HC4017_RESET_REMOVAL_NS: TimeNs = 15;

// ---------- 74HC157 (siehe chips/hc157.rs) ----------
pub const HC157_DATA_TO_Y_NS: TimeNs = 11;
pub const HC157_ENABLE_TO_Y_NS: TimeNs = 11;
pub const HC157_SELECT_TO_Y_NS: TimeNs = 12;
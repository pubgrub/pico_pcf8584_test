#![allow(dead_code)]

use crate::TimeNs;

// ============================================================
// Zentrale Timing-Konstanten für die Simulation
// Annahme: typische 74HC-Werte bei ca. 5 V
// ============================================================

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


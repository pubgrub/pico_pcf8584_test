#![allow(dead_code, unused_imports)]

use crate::chip::{Chip, ChipContext};
use crate::types::SimError;
use crate::{LogicLevel, PinId, TimeNs};

// ---- 74HC393 timing (datasheet-derived; see datasheets/74HC393.PDF) ----
// Typical 74HC values at ~5 V. Used as reference defaults when constructing
// `Hc393Section` instances; the chip stores delays as struct fields.
pub const HC393_CLK_TO_Q0_NS: TimeNs = 12;
pub const HC393_RIPPLE_STAGE_NS: TimeNs = 12;
pub const HC393_RESET_TO_Q_NS: TimeNs = 11;
pub const HC393_MIN_CLOCK_PULSE_NS: TimeNs = 16;
pub const HC393_MIN_RESET_PULSE_NS: TimeNs = 16;
pub const HC393_RECOVERY_RESET_TO_CLK_NS: TimeNs = 9;

#[derive(Clone, Copy, Debug)]
pub struct Hc393Section {
    pub clk: PinId,
    pub mr: PinId,
    pub q0: PinId,
    pub q1: PinId,
    pub q2: PinId,
    pub q3: PinId,

    pub clk_to_q_ns: TimeNs,
    pub ripple_q_ns: TimeNs,

    pub last_clk: LogicLevel,
}

impl Hc393Section {
    pub const fn new(
        clk: PinId,
        mr: PinId,
        q0: PinId,
        q1: PinId,
        q2: PinId,
        q3: PinId,
        clk_to_q_ns: TimeNs,
        ripple_q_ns: TimeNs,
    ) -> Self {
        Self {
            clk,
            mr,
            q0,
            q1,
            q2,
            q3,
            clk_to_q_ns,
            ripple_q_ns,
            last_clk: LogicLevel::Low,
        }
    }
}
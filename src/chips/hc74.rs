#![allow(dead_code)]

use crate::{LogicLevel, PinId, TimeNs};

// ---- 74HC74 timing (datasheet-derived) ----
// Typical 74HC values at ~5 V. Reference defaults for constructing `Hc74`
// instances; the chip stores delays as struct fields.
pub const HC74_CLK_TO_Q_NS: TimeNs = 14;
pub const HC74_PRE_TO_Q_NS: TimeNs = 15;
pub const HC74_CLR_TO_Q_NS: TimeNs = 16;
pub const HC74_ASYNC_TO_Q_NS: TimeNs = 16;
pub const HC74_MIN_CLOCK_PULSE_NS: TimeNs = 20;
pub const HC74_MIN_ASYNC_PULSE_NS: TimeNs = 20;
pub const HC74_SETUP_D_TO_CLK_NS: TimeNs = 15;
pub const HC74_HOLD_D_TO_CLK_NS: TimeNs = 3;
pub const HC74_RECOVERY_ASYNC_TO_CLK_NS: TimeNs = 8;

#[derive(Clone, Copy, Debug)]
pub struct Hc74 {
    pub d: PinId,
    pub clk: PinId,
    pub pre_n: PinId,
    pub clr_n: PinId,
    pub q: PinId,
    pub qn: PinId,
    pub clk_to_q_ns: TimeNs,
    pub async_to_q_ns: TimeNs,
    pub last_clk: LogicLevel,
}

impl Hc74 {
    pub const fn new(
        d: PinId,
        clk: PinId,
        pre_n: PinId,
        clr_n: PinId,
        q: PinId,
        qn: PinId,
        clk_to_q_ns: TimeNs,
        async_to_q_ns: TimeNs,
    ) -> Self {
        Self {
            d,
            clk,
            pre_n,
            clr_n,
            q,
            qn,
            clk_to_q_ns,
            async_to_q_ns,
            last_clk: LogicLevel::Low,
        }
    }
}
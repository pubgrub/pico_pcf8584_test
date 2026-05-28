#![allow(dead_code)]

use crate::{LogicLevel, PinId, TimeNs};

// ---- 74HC4017 timing (datasheet-derived) ----
pub const HC4017_CLK_TO_Q_NS: TimeNs = 25;
pub const HC4017_CLK_TO_COUT_NS: TimeNs = 25;
pub const HC4017_RESET_TO_Q_NS: TimeNs = 25;
pub const HC4017_RESET_TO_COUT_NS: TimeNs = 25;
pub const HC4017_MIN_CLOCK_PULSE_NS: TimeNs = 15;
pub const HC4017_MIN_RESET_PULSE_NS: TimeNs = 15;
pub const HC4017_CKEN_SETUP_NS: TimeNs = 10;
pub const HC4017_CKEN_HOLD_NS: TimeNs = 15;
pub const HC4017_RESET_REMOVAL_NS: TimeNs = 15;

#[derive(Clone, Copy, Debug)]
pub struct Hc4017 {
    pub clk: PinId,
    pub cken: PinId,   // active LOW enable, HIGH = inhibit
    pub mr: PinId,     // async master reset, active HIGH
    pub cout: PinId,

    pub q: [PinId; 10],

    pub clk_to_q_ns: TimeNs,
    pub clk_to_cout_ns: TimeNs,
    pub reset_to_q_ns: TimeNs,
    pub reset_to_cout_ns: TimeNs,

    pub last_clk: LogicLevel,
    pub state: u8, // 0..9
}

impl Hc4017 {
    pub const fn new(
        clk: PinId,
        cken: PinId,
        mr: PinId,
        cout: PinId,
        q: [PinId; 10],
        clk_to_q_ns: TimeNs,
        clk_to_cout_ns: TimeNs,
        reset_to_q_ns: TimeNs,
        reset_to_cout_ns: TimeNs,
    ) -> Self {
        Self {
            clk,
            cken,
            mr,
            cout,
            q,
            clk_to_q_ns,
            clk_to_cout_ns,
            reset_to_q_ns,
            reset_to_cout_ns,
            last_clk: LogicLevel::Low,
            state: 0,
        }
    }
}
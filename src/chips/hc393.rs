#![allow(dead_code)]

use crate::{LogicLevel, PinId, TimeNs};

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
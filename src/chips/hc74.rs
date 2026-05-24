#![allow(dead_code)]

use crate::{LogicLevel, PinId, TimeNs};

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
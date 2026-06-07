#![allow(dead_code)]

use crate::chip::{Chip, ChipContext};
use crate::types::SimError;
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

impl Chip for Hc74 {
    fn on_event(
        &mut self,
        _pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        let d = ctx.pin(self.d);
        let clk = ctx.pin(self.clk);
        let pre_n = ctx.pin(self.pre_n);
        let clr_n = ctx.pin(self.clr_n);

        if pre_n == LogicLevel::Low && clr_n == LogicLevel::Low {
            ctx.schedule_rel(self.async_to_q_ns, self.q, LogicLevel::High)?;
            ctx.schedule_rel(self.async_to_q_ns, self.qn, LogicLevel::High)?;
        } else if clr_n == LogicLevel::Low {
            ctx.schedule_rel(self.async_to_q_ns, self.q, LogicLevel::Low)?;
            ctx.schedule_rel(self.async_to_q_ns, self.qn, LogicLevel::High)?;
        } else if pre_n == LogicLevel::Low {
            ctx.schedule_rel(self.async_to_q_ns, self.q, LogicLevel::High)?;
            ctx.schedule_rel(self.async_to_q_ns, self.qn, LogicLevel::Low)?;
        } else {
            let rising_edge = self.last_clk == LogicLevel::Low && clk == LogicLevel::High;
            if rising_edge {
                ctx.schedule_rel(self.clk_to_q_ns, self.q, d)?;
                ctx.schedule_rel(self.clk_to_q_ns, self.qn, d.not())?;
            }
        }

        self.last_clk = clk;
        Ok(())
    }

    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        self.on_event(0, ctx)
    }

    fn for_each_input_pin(
        &self,
        f: &mut dyn FnMut(PinId) -> Result<(), SimError>,
    ) -> Result<(), SimError> {
        f(self.d)?;
        f(self.clk)?;
        f(self.pre_n)?;
        f(self.clr_n)?;
        Ok(())
    }
}

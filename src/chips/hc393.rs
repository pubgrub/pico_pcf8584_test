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

impl Chip for Hc393Section {
    /// Mirror of `Simulator::evaluate_hc393`: on `mr == High` reset all four
    /// outputs; on a CLK falling edge ripple Q0 → Q3 with carry-only
    /// propagation. Reads pins via `ctx`, schedules edges via `ctx`,
    /// mutates `self.last_clk` in place.
    fn on_event(
        &mut self,
        _pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        let clk = ctx.pin(self.clk);
        let mr = ctx.pin(self.mr);

        if mr == LogicLevel::High {
            ctx.schedule_rel(self.clk_to_q_ns, self.q0, LogicLevel::Low)?;
            ctx.schedule_rel(self.clk_to_q_ns, self.q1, LogicLevel::Low)?;
            ctx.schedule_rel(self.clk_to_q_ns, self.q2, LogicLevel::Low)?;
            ctx.schedule_rel(self.clk_to_q_ns, self.q3, LogicLevel::Low)?;
            self.last_clk = clk;
            return Ok(());
        }

        let falling_edge = self.last_clk == LogicLevel::High && clk == LogicLevel::Low;
        self.last_clk = clk;

        if !falling_edge {
            return Ok(());
        }

        let q0_old = ctx.pin(self.q0);
        let q1_old = ctx.pin(self.q1);
        let q2_old = ctx.pin(self.q2);
        let q3_old = ctx.pin(self.q3);

        let t0 = ctx.now().saturating_add(self.clk_to_q_ns);
        let q0_new = q0_old.not();
        if ctx.pin(self.q0) != q0_new {
            ctx.schedule_abs(t0, self.q0, q0_new)?;
        }

        let carry0 = q0_old == LogicLevel::High && q0_new == LogicLevel::Low;
        if !carry0 {
            return Ok(());
        }

        let t1 = t0.saturating_add(self.ripple_q_ns);
        let q1_new = q1_old.not();
        if ctx.pin(self.q1) != q1_new {
            ctx.schedule_abs(t1, self.q1, q1_new)?;
        }

        let carry1 = q1_old == LogicLevel::High && q1_new == LogicLevel::Low;
        if !carry1 {
            return Ok(());
        }

        let t2 = t1.saturating_add(self.ripple_q_ns);
        let q2_new = q2_old.not();
        if ctx.pin(self.q2) != q2_new {
            ctx.schedule_abs(t2, self.q2, q2_new)?;
        }

        let carry2 = q2_old == LogicLevel::High && q2_new == LogicLevel::Low;
        if !carry2 {
            return Ok(());
        }

        let t3 = t2.saturating_add(self.ripple_q_ns);
        let q3_new = q3_old.not();
        if ctx.pin(self.q3) != q3_new {
            ctx.schedule_abs(t3, self.q3, q3_new)?;
        }

        Ok(())
    }

    /// Mirror of `Simulator::initialize_393`: latch the current CLK level
    /// so the first event is correctly classified as edge / non-edge.
    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        self.last_clk = ctx.pin(self.clk);
        Ok(())
    }

    fn for_each_input_pin(
        &self,
        f: &mut dyn FnMut(PinId) -> Result<(), SimError>,
    ) -> Result<(), SimError> {
        f(self.clk)?;
        f(self.mr)?;
        Ok(())
    }
}
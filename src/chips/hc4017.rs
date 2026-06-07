#![allow(dead_code)]

use crate::chip::{Chip, ChipContext};
use crate::types::SimError;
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

    fn force_4017_outputs(&self, ctx: &mut dyn ChipContext, state: u8) -> Result<(), SimError> {
        for idx in 0..10 {
            let level = if idx as u8 == state {
                LogicLevel::High
            } else {
                LogicLevel::Low
            };
            ctx.schedule_rel(self.reset_to_q_ns, self.q[idx], level)?;
        }

        let cout_level = if state < 5 {
            LogicLevel::Low
        } else {
            LogicLevel::High
        };
        ctx.schedule_rel(self.reset_to_cout_ns, self.cout, cout_level)?;

        Ok(())
    }

    fn step_4017_outputs(&self, ctx: &mut dyn ChipContext, old_state: u8, new_state: u8) -> Result<(), SimError> {
        ctx.schedule_rel(self.clk_to_q_ns, self.q[old_state as usize], LogicLevel::Low)?;
        ctx.schedule_rel(self.clk_to_q_ns, self.q[new_state as usize], LogicLevel::High)?;

        let old_cout = if old_state < 5 { LogicLevel::Low } else { LogicLevel::High };
        let new_cout = if new_state < 5 { LogicLevel::Low } else { LogicLevel::High };

        if old_cout != new_cout {
            ctx.schedule_rel(self.clk_to_cout_ns, self.cout, new_cout)?;
        }

        Ok(())
    }
}

impl Chip for Hc4017 {
    fn on_event(
        &mut self,
        _pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        let clk = ctx.pin(self.clk);
        let cken = ctx.pin(self.cken);
        let mr = ctx.pin(self.mr);

        if mr == LogicLevel::High {
            self.state = 0;
            self.last_clk = clk;
            self.force_4017_outputs(ctx, 0)?;
            return Ok(());
        }

        let rising_edge = self.last_clk == LogicLevel::Low && clk == LogicLevel::High;
        self.last_clk = clk;

        if !rising_edge {
            return Ok(());
        }

        if cken == LogicLevel::High {
            return Ok(());
        }

        let old_state = self.state;
        let new_state = if old_state >= 9 { 0 } else { old_state + 1 };

        self.state = new_state;
        self.step_4017_outputs(ctx, old_state, new_state)?;

        Ok(())
    }

    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        self.force_4017_outputs(ctx, 0)?;
        self.last_clk = ctx.pin(self.clk);
        self.state = 0;
        Ok(())
    }

    fn for_each_input_pin(
        &self,
        f: &mut dyn FnMut(PinId) -> Result<(), SimError>,
    ) -> Result<(), SimError> {
        f(self.clk)?;
        f(self.cken)?;
        f(self.mr)?;
        Ok(())
    }
}

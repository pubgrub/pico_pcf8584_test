#![allow(dead_code)]

use crate::chip::{Chip, ChipContext};
use crate::types::SimError;
use crate::{LogicLevel, PinId, TimeNs};

// ---- 74HC157 timing (datasheet-derived) ----
pub const HC157_DATA_TO_Y_NS: TimeNs = 11;
pub const HC157_ENABLE_TO_Y_NS: TimeNs = 11;
pub const HC157_SELECT_TO_Y_NS: TimeNs = 12;

#[derive(Clone, Copy, Debug)]
pub struct Hc157 {
    pub enable_n: PinId,
    pub select: PinId,

    pub a: [PinId; 4],
    pub b: [PinId; 4],
    pub y: [PinId; 4],

    pub data_to_y_ns: TimeNs,
    pub enable_to_y_ns: TimeNs,
    pub select_to_y_ns: TimeNs,
}

impl Hc157 {
    pub const fn new(
        enable_n: PinId,
        select: PinId,
        a: [PinId; 4],
        b: [PinId; 4],
        y: [PinId; 4],
        data_to_y_ns: TimeNs,
        enable_to_y_ns: TimeNs,
        select_to_y_ns: TimeNs,
    ) -> Self {
        Self {
            enable_n,
            select,
            a,
            b,
            y,
            data_to_y_ns,
            enable_to_y_ns,
            select_to_y_ns,
        }
    }
}

impl Chip for Hc157 {
    fn on_event(
        &mut self,
        _pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        let enable_n = ctx.pin(self.enable_n);
        let select = ctx.pin(self.select);

        for idx in 0..4 {
            let old_y = ctx.pin(self.y[idx]);

            let (new_y, delay_ns) = if enable_n == LogicLevel::High {
                (LogicLevel::Low, self.enable_to_y_ns)
            } else {
                let selected = if select == LogicLevel::Low {
                    ctx.pin(self.a[idx])
                } else {
                    ctx.pin(self.b[idx])
                };

                let delay = self.data_to_y_ns.max(self.select_to_y_ns);
                (selected, delay)
            };

            if new_y != old_y {
                ctx.schedule_rel(delay_ns, self.y[idx], new_y)?;
            }
        }

        Ok(())
    }

    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        self.on_event(0, ctx)
    }

    fn for_each_input_pin(
        &self,
        f: &mut dyn FnMut(PinId) -> Result<(), SimError>,
    ) -> Result<(), SimError> {
        f(self.enable_n)?;
        f(self.select)?;
        for idx in 0..4 {
            f(self.a[idx])?;
            f(self.b[idx])?;
        }
        Ok(())
    }
}

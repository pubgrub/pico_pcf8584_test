#![allow(dead_code)]

use crate::chip::{Chip, ChipContext};
use crate::{LogicLevel, MAX_GATE_INPUTS, TimeNs};
use crate::types::SimError;

// ---- Gate propagation delays (per-kind; typical 74HC at ~5 V) ----
// `DELAY_WIRE_NS` is the minimum scheduling delta — keep it nonzero so the
// engine never collapses simultaneous events into a single tick.
// NOT gates are slightly slower per project decision; all other standard
// gates share a 10 ns default.
pub const DELAY_WIRE_NS: TimeNs = 1;
pub const DELAY_NOT_NS: TimeNs = 15;
pub const DELAY_AND2_NS: TimeNs = 10;
pub const DELAY_AND4_NS: TimeNs = 10;
pub const DELAY_OR2_NS: TimeNs = 10;
pub const DELAY_NAND2_NS: TimeNs = 10;
pub const DELAY_NAND4_NS: TimeNs = 10;
pub const DELAY_NOR2_NS: TimeNs = 10;
pub const DELAY_XOR2_NS: TimeNs = 10;

/// Art des Gatters
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateKind {
    Not,
    And2,
    And4,
    Or2,
    Nand2,
    Nand4,
    Wire,
}

impl GateKind {
    #[inline]
    pub fn eval(&self, inputs: &[LogicLevel]) -> LogicLevel {
        match self {
            GateKind::Not => inputs[0].not(),
            GateKind::And2 => LogicLevel::from_bool(inputs[0].as_bool() & inputs[1].as_bool()),
            GateKind::And4 => LogicLevel::from_bool(inputs[0].as_bool() & inputs[1].as_bool() & inputs[2].as_bool() & inputs[3].as_bool()),
            GateKind::Or2 => LogicLevel::from_bool(inputs[0].as_bool() | inputs[1].as_bool()),
            GateKind::Nand2 => LogicLevel::from_bool(!(inputs[0].as_bool() & inputs[1].as_bool())),
            GateKind::Nand4 => LogicLevel::from_bool(!(inputs[0].as_bool() & inputs[1].as_bool() & inputs[2].as_bool() & inputs[3].as_bool())),
            GateKind::Wire => inputs[0],
        }
    }
}

/// Gatter-Struktur
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub kind: GateKind,
    pub delay_ns: TimeNs,
    pub inputs: [crate::PinId; MAX_GATE_INPUTS],
    pub input_count: usize,
    pub output: crate::PinId,
}

impl Gate {
    pub const fn new1(kind: GateKind, delay_ns: TimeNs, in0: crate::PinId, output: crate::PinId) -> Self {
        Self {
            kind,
            delay_ns,
            inputs: [in0, 0, 0, 0],
            input_count: 1,
            output,
        }
    }

    pub const fn new2(
        kind: GateKind,
        delay_ns: TimeNs,
        in0: crate::PinId,
        in1: crate::PinId,
        output: crate::PinId,
    ) -> Self {
        Self {
            kind,
            delay_ns,
            inputs: [in0, in1, 0, 0],
            input_count: 2,
            output,
        }
    }

    pub const fn new4(
        kind: GateKind,
        delay_ns: TimeNs,
        in0: crate::PinId,
        in1: crate::PinId,
        in2: crate::PinId,
        in3: crate::PinId,
        output: crate::PinId,
    ) -> Self {
        Self {
            kind,
            delay_ns,
            inputs: [in0, in1, in2, in3],
            input_count: 4,
            output,
        }
    }
}

impl Chip for Gate {
    fn on_event(
        &mut self,
        _pin: crate::PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        let mut input_values = [LogicLevel::Low; MAX_GATE_INPUTS];

        for idx in 0..self.input_count {
            input_values[idx] = ctx.pin(self.inputs[idx]);
        }

        let new_value = self.kind.eval(&input_values[..self.input_count]);

        // ---------------------------------------------------------------------
        // Lektion: Transport-Delay statt Inertial-Delay (Die "Gatter-Todesfalle")
        // Wir verzichten bewusst auf `if new_value != old_value`! 
        // Würden wir redundante Werte blockieren, verschluckt das Gatter bei 
        // synchronen Eingangsflanken das rettende Korrektur-Event für die Queue 
        // und das System friert ein. Die Filterung geschieht sicher in simulator.rs.
        // ---------------------------------------------------------------------
        ctx.schedule_rel(self.delay_ns, self.output, new_value)?;

        Ok(())
    }

    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        self.on_event(0, ctx)
    }

    fn for_each_input_pin(
        &self,
        f: &mut dyn FnMut(crate::PinId) -> Result<(), SimError>,
    ) -> Result<(), SimError> {
        for idx in 0..self.input_count {
            f(self.inputs[idx])?;
        }
        Ok(())
    }
}

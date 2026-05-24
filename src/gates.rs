#![allow(dead_code)]

use crate::{LogicLevel, MAX_GATE_INPUTS, TimeNs};

/// Art des Gatters
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateKind {
    Not,
    And2,
    Or2,
    Nand4,
    Wire,
}

impl GateKind {
    #[inline]
    pub fn eval(&self, inputs: &[LogicLevel]) -> LogicLevel {
        match self {
            GateKind::Not => inputs[0].not(),
            GateKind::And2 => LogicLevel::from_bool(inputs[0].as_bool() & inputs[1].as_bool()),
            GateKind::Or2 => LogicLevel::from_bool(inputs[0].as_bool() | inputs[1].as_bool()),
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
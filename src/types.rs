#![allow(dead_code)]

use core::cmp::Ordering;

// ============================================================
// Basistypen und Konstanten für den Simulator
// ============================================================

pub type TimeNs = u64;
pub type PinId = usize;
pub type ChipId = usize;
pub type GateId = usize;
pub type FfId = usize;
pub type Counter393Id = usize;
pub type Counter4017Id = usize;
pub type Mux157Id = usize;

pub const MAX_PINS: usize = 64;
pub const MAX_GATES: usize = 32;
pub const MAX_EVENTS: usize = 256;
pub const MAX_FANOUT: usize = 8;
pub const MAX_GATE_INPUTS: usize = 4;
pub const MAX_FFS: usize = 8;
pub const MAX_393: usize = 4;
pub const MAX_4017: usize = 4;
pub const MAX_157: usize = 4;
pub const MAX_CHIPS: usize = 32;

// Logic Level
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicLevel {
    Low,
    High,
}

impl LogicLevel {
    #[inline]
    pub const fn from_bool(v: bool) -> Self {
        if v {
            Self::High
        } else {
            Self::Low
        }
    }

    #[inline]
    pub const fn as_bool(self) -> bool {
        matches!(self, Self::High)
    }

    #[inline]
    pub const fn not(self) -> Self {
        match self {
            Self::Low => Self::High,
            Self::High => Self::Low,
        }
    }
}

// Event
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub time: TimeNs,
    pub pin: PinId,
    pub value: LogicLevel,
    pub seq: u32,
}

impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        self.time
            .cmp(&other.time)
            .then_with(|| self.seq.cmp(&other.seq))
    }
}

impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// PinState
#[derive(Clone, Copy, Debug)]
pub struct PinState {
    pub current: LogicLevel,
    pub previous: LogicLevel,
}

impl PinState {
    pub const fn new() -> Self {
        Self {
            current: LogicLevel::Low,
            previous: LogicLevel::Low,
        }
    }
}

// SimError
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimError {
    GateListFull,
    EventQueueFull,
    FanoutFull,
    InvalidPin,
    CounterListFull,
    Counter4017ListFull,
    Mux157ListFull,
    ChipListFull,
}
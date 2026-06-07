#![allow(dead_code)]

//! `Chip` trait and `AnyChip` enum — the abstraction the simulator uses
//! to talk to every kind of simulated chip without knowing its concrete
//! type.
//!
//! This file deliberately contains only the type definitions. `impl Chip`
//! blocks for individual chips live in their own files under `chips/` and
//! `gates/`. `Simulator` will implement `ChipContext` so chips can read
//! pin levels and schedule edges without depending on the engine type.

use crate::chips::{At28c256, Hc157, Hc393Section, Hc4017, Hc74, Hm62256};
use crate::gates::Gate;
use crate::types::{LogicLevel, PinId, SimError, TimeNs};

/// Subset of `Simulator` capabilities a chip needs during event handling.
///
/// Chips depend on this trait, not on `Simulator` directly — that is the
/// dependency inversion that lets the engine stop knowing chip types.
pub trait ChipContext {
    fn pin(&self, id: PinId) -> LogicLevel;
    fn now(&self) -> TimeNs;
    fn schedule_abs(
        &mut self,
        time: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError>;
    fn schedule_rel(
        &mut self,
        delay_ns: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError>;
}

/// A simulated chip. The engine calls `on_event` whenever any net the
/// chip is subscribed to changes level. The chip reads input pins via
/// `ctx`, schedules output edges via `ctx`, and updates its own internal
/// state through `&mut self`.
pub trait Chip {
    /// React to a net-level change. `pin` is the net that just changed;
    /// the chip may filter for ones it actually cares about.
    fn on_event(
        &mut self,
        pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError>;

    /// One-time initialization after wiring, before the event loop runs.
    /// Default is no-op so pure-combinational chips do not need to
    /// implement it.
    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        let _ = ctx;
        Ok(())
    }

    /// Enumerate every pin this chip listens to. Called once at
    /// registration time so the simulator can build its fanout table.
    /// The callback returns `Err` to short-circuit (e.g. on invalid pin
    /// or full fanout). Output pins are intentionally not enumerated.
    fn for_each_input_pin(
        &self,
        f: &mut dyn FnMut(PinId) -> Result<(), SimError>,
    ) -> Result<(), SimError>;
}

/// Enum-dispatch wrapper. `Simulator` stores a single
/// `Vec<AnyChip, MAX_CHIPS>` once migration is complete; adding a new
/// chip is one new variant here plus its own `impl Chip` block.
///
/// `#[allow(dead_code)]` at the file level keeps this compiling while
/// the variants are not yet constructed anywhere. Removed in a later
/// step when `Simulator` starts using `AnyChip`.
#[derive(Clone, Copy, Debug)]
pub enum AnyChip {
    Hc74(Hc74),
    Hc393(Hc393Section),
    Hc4017(Hc4017),
    Hc157(Hc157),
    Hm62256(Hm62256),
    At28c256(At28c256),
    Gate(Gate),
}

impl Chip for AnyChip {
    #[inline]
    fn on_event(
        &mut self,
        pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        match self {
            Self::Hc74(chip) => chip.on_event(pin, ctx),
            Self::Hc393(chip) => chip.on_event(pin, ctx),
            Self::Hc4017(chip) => chip.on_event(pin, ctx),
            Self::Hc157(chip) => chip.on_event(pin, ctx),
            Self::Hm62256(chip) => chip.on_event(pin, ctx),
            Self::At28c256(chip) => chip.on_event(pin, ctx),
            Self::Gate(chip) => chip.on_event(pin, ctx),
        }
    }

    #[inline]
    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        match self {
            Self::Hc74(chip) => chip.initialize(ctx),
            Self::Hc393(chip) => chip.initialize(ctx),
            Self::Hc4017(chip) => chip.initialize(ctx),
            Self::Hc157(chip) => chip.initialize(ctx),
            Self::Hm62256(chip) => chip.initialize(ctx),
            Self::At28c256(chip) => chip.initialize(ctx),
            Self::Gate(chip) => chip.initialize(ctx),
        }
    }

    #[inline]
    fn for_each_input_pin(
        &self,
        f: &mut dyn FnMut(PinId) -> Result<(), SimError>,
    ) -> Result<(), SimError> {
        match self {
            Self::Hc74(chip) => chip.for_each_input_pin(f),
            Self::Hc393(chip) => chip.for_each_input_pin(f),
            Self::Hc4017(chip) => chip.for_each_input_pin(f),
            Self::Hc157(chip) => chip.for_each_input_pin(f),
            Self::Hm62256(chip) => chip.for_each_input_pin(f),
            Self::At28c256(chip) => chip.for_each_input_pin(f),
            Self::Gate(chip) => chip.for_each_input_pin(f),
        }
    }
}

impl From<crate::chips::Hc74> for AnyChip {
    #[inline]
    fn from(c: crate::chips::Hc74) -> Self { Self::Hc74(c) }
}
impl From<crate::chips::Hc393Section> for AnyChip {
    #[inline]
    fn from(c: crate::chips::Hc393Section) -> Self { Self::Hc393(c) }
}
impl From<crate::chips::Hc4017> for AnyChip {
    #[inline]
    fn from(c: crate::chips::Hc4017) -> Self { Self::Hc4017(c) }
}
impl From<crate::chips::Hc157> for AnyChip {
    #[inline]
    fn from(c: crate::chips::Hc157) -> Self { Self::Hc157(c) }
}
impl From<crate::chips::Hm62256> for AnyChip {
    #[inline]
    fn from(c: crate::chips::Hm62256) -> Self { Self::Hm62256(c) }
}
impl From<crate::chips::At28c256> for AnyChip {
    #[inline]
    fn from(c: crate::chips::At28c256) -> Self { Self::At28c256(c) }
}
impl From<crate::gates::Gate> for AnyChip {
    #[inline]
    fn from(c: crate::gates::Gate) -> Self { Self::Gate(c) }
}

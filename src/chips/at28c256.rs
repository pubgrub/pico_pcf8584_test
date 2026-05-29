#![allow(dead_code)]

//! AT28C256-15U — 32K x 8 EEPROM, treated as ROM in this design.
//!
//! The real part is 8 bits wide and *is* writable, but writing an
//! EEPROM correctly requires modelling page-write timing (1–10 ms
//! tWC, write polling, data-protect sequences). This design uses the
//! chip strictly for read-only access to compile-time content (PCF8584
//! init sequence + 14-segment lookup table), so the simulation models
//! it as ROM and ignores any write attempt.
//!
//! As with `Hm62256`, two physical chips form one logical 16-bit-wide
//! ROM; the simulation models the 16-bit fiction rather than two
//! coupled 8-bit chips.
//!
//! Pin layout:
//! - `a[0..8]`  — 8 address inputs (real chip has 15; upper 7 grounded
//!                in wiring, not modelled).
//! - `d[0..16]` — 16 data outputs.
//! - `cs_n`     — active-LOW chip enable.
//! - `oe_n`     — active-LOW output enable.
//! - (no WE_N — writes are not modelled.)
//!
//! In the PCF8584 sequencer `cs_n` and `oe_n` are tied permanently LOW.
//!
//! Storage is a `'static` slice reference rather than an owned array.
//! ROM contents are compile-time-known and live in flash; carrying a
//! `[u16; 256]` inline would waste 512 bytes per `AnyChip` slot for
//! a chip whose contents never change. (The chip vec is still sized to
//! the largest variant — `Hm62256` — so this is a wash today, but
//! future ROM-only configurations could shrink `AnyChip`.)
//!
//! Timings are datasheet-derived (`datasheets/AT28C256-15PU.PDF`, -15
//! speed grade) and live in this file. Each `At28c256` instance stores
//! the delay it actually uses (`t_acc_ns`) as a struct field, populated
//! at construction time from these constants.

use crate::chip::{Chip, ChipContext};
use crate::types::SimError;
use crate::{LogicLevel, PinId, TimeNs};

pub const AT28C256_WORDS: usize = 256;

// ---- AT28C256-15 timing (datasheets/AT28C256-15PU.PDF, -15 speed grade) --
// Read path only — write semantics (page-write, data-protect, write
// polling) are intentionally not modelled; see module docstring.
//   tACC — address access time (address valid → data valid)
//   tCE  — chip-enable access time (CE_N low → data valid)
//   tOE  — output-enable to output valid
//   tDF  — output-disable to high-Z
//   tOH  — output hold from address change
// In the PCF8584 sequencer CE_N and OE_N are tied permanently LOW, so
// only tACC matters at runtime.
pub const AT28C256_T_ACC_NS: TimeNs = 150;
pub const AT28C256_T_CE_NS: TimeNs = 150;
pub const AT28C256_T_OE_NS: TimeNs = 70;
pub const AT28C256_T_DF_NS: TimeNs = 50;
pub const AT28C256_T_OH_NS: TimeNs = 0;

#[derive(Clone, Copy, Debug)]
pub struct At28c256 {
    pub a: [PinId; 8],
    pub d: [PinId; 16],
    pub cs_n: PinId,
    pub oe_n: PinId,

    pub storage: &'static [u16; AT28C256_WORDS],

    /// Address-to-data delay (tACC). AT28C256-15: 150 ns.
    pub t_acc_ns: TimeNs,
}

impl At28c256 {
    pub const fn new(
        a: [PinId; 8],
        d: [PinId; 16],
        cs_n: PinId,
        oe_n: PinId,
        storage: &'static [u16; AT28C256_WORDS],
        t_acc_ns: TimeNs,
    ) -> Self {
        Self {
            a,
            d,
            cs_n,
            oe_n,
            storage,
            t_acc_ns,
        }
    }

    fn read_address(&self, ctx: &dyn ChipContext) -> u8 {
        let mut addr: u8 = 0;
        for bit in 0..8 {
            if ctx.pin(self.a[bit]) == LogicLevel::High {
                addr |= 1 << bit;
            }
        }
        addr
    }

    fn drive_data(
        &self,
        ctx: &mut dyn ChipContext,
        word: u16,
        delay_ns: TimeNs,
    ) -> Result<(), SimError> {
        for bit in 0..16 {
            let level = if (word >> bit) & 1 == 1 {
                LogicLevel::High
            } else {
                LogicLevel::Low
            };
            if ctx.pin(self.d[bit]) != level {
                ctx.schedule_rel(delay_ns, self.d[bit], level)?;
            }
        }
        Ok(())
    }

    fn is_outputting(&self, ctx: &dyn ChipContext) -> bool {
        ctx.pin(self.cs_n) == LogicLevel::Low
            && ctx.pin(self.oe_n) == LogicLevel::Low
    }
}

impl Chip for At28c256 {
    fn on_event(
        &mut self,
        _pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        if self.is_outputting(ctx) {
            let addr = self.read_address(ctx);
            let word = self.storage[addr as usize];
            self.drive_data(ctx, word, self.t_acc_ns)?;
        } else {
            self.drive_data(ctx, 0, self.t_acc_ns)?;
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
        for &p in self.a.iter() {
            f(p)?;
        }
        f(self.cs_n)?;
        f(self.oe_n)?;
        Ok(())
    }
}

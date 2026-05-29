#![allow(dead_code)]

//! HM62256ALP-10 — 32K x 8 SRAM, modelled as a 16-bit-wide logical chip.
//!
//! The real part is 8 bits wide; this simulation pairs two of them as a
//! single 16-bit-wide logical RAM. Bus-level behaviour is identical to
//! that of a hypothetical single 16-bit chip with shared address and
//! control lines, so we model the fiction rather than two coupled chips.
//! If a future need arises to model split-chip timing skew, this can
//! become two `Hm62256` instances sharing nets via `circuits.rs`.
//!
//! Pin layout:
//! - `a[0..8]`  — 8 address inputs (real chip has 15, but the PCF8584
//!                sequencer only uses 256 words, so the upper 7 lines
//!                are tied to ground in wiring and not modelled here).
//! - `d[0..16]` — 16 data lines (output during reads; sampled during
//!                writes when `we_n` falls).
//! - `cs_n`     — active-LOW chip select.
//! - `oe_n`     — active-LOW output enable.
//! - `we_n`     — active-LOW write enable.
//!
//! In the PCF8584 sequencer `cs_n` and `oe_n` are tied permanently LOW;
//! `we_n` is held HIGH because writes happen externally (the sequencer
//! only reads). The chip nevertheless models the full read/write
//! interface so other circuits can drive it normally.
//!
//! Timings are datasheet-derived (`datasheets/HM62256A.PDF`, -10 speed
//! grade) and live in this file. Each `Hm62256` instance stores the
//! delays it actually uses as struct fields, populated at construction
//! time from these constants.

use crate::chip::{Chip, ChipContext};
use crate::types::SimError;
use crate::{LogicLevel, PinId, TimeNs};

pub const HM62256_WORDS: usize = 256;

// ---- HM62256ALP-10 timing (datasheets/HM62256A.PDF, -10 speed grade) ----
// Read path:
//   tAA   — address access time (address valid → data valid)
//   tACS  — chip-select access time (CS_N low → data valid)
//   tOE   — output-enable to output valid
//   tOH   — output hold from address change (data stable after addr change)
// Write path:
//   tWC   — write cycle time (end-to-end)
//   tWP   — write pulse width (WE_N low duration)
//   tCW   — CS_N low to end of write
//   tAW   — address valid to end of write
//   tAS   — address setup before write begins
//   tDW   — data valid to end of write (data setup before write ends)
//   tDH   — data hold from end of write
//   tWR   — write recovery time after WE_N or CS_N goes high
// In the PCF8584 sequencer CS_N and OE_N are tied permanently LOW and
// WE_N is held HIGH (the sequencer only reads), so only tAA matters at
// runtime. The write-side constants stay defined for future circuits.
pub const HM62256_T_AA_NS: TimeNs = 100;
pub const HM62256_T_ACS_NS: TimeNs = 100;
pub const HM62256_T_OE_NS: TimeNs = 50;
pub const HM62256_T_OH_NS: TimeNs = 10;
pub const HM62256_T_WC_NS: TimeNs = 100;
pub const HM62256_T_WP_NS: TimeNs = 60;
pub const HM62256_T_CW_NS: TimeNs = 80;
pub const HM62256_T_AW_NS: TimeNs = 80;
pub const HM62256_T_AS_NS: TimeNs = 0;
pub const HM62256_T_DW_NS: TimeNs = 40;
pub const HM62256_T_DH_NS: TimeNs = 0;
pub const HM62256_T_WR_NS: TimeNs = 0;

#[derive(Clone, Copy, Debug)]
pub struct Hm62256 {
    pub a: [PinId; 8],
    pub d: [PinId; 16],
    pub cs_n: PinId,
    pub oe_n: PinId,
    pub we_n: PinId,

    pub storage: [u16; HM62256_WORDS],

    /// Address-to-data delay (tAA). HM62256-10: 100 ns.
    pub t_aa_ns: TimeNs,
    /// WE_N falling-edge → storage latched (tWP/tDW combined).
    pub t_we_ns: TimeNs,

    pub last_we_n: LogicLevel,
}

impl Hm62256 {
    pub const fn new(
        a: [PinId; 8],
        d: [PinId; 16],
        cs_n: PinId,
        oe_n: PinId,
        we_n: PinId,
        initial: [u16; HM62256_WORDS],
        t_aa_ns: TimeNs,
        t_we_ns: TimeNs,
    ) -> Self {
        Self {
            a,
            d,
            cs_n,
            oe_n,
            we_n,
            storage: initial,
            t_aa_ns,
            t_we_ns,
            last_we_n: LogicLevel::High,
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

    fn read_data_bus(&self, ctx: &dyn ChipContext) -> u16 {
        let mut word: u16 = 0;
        for bit in 0..16 {
            if ctx.pin(self.d[bit]) == LogicLevel::High {
                word |= 1 << bit;
            }
        }
        word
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

    /// `true` when this chip is selected and output-enabled.
    fn is_outputting(&self, ctx: &dyn ChipContext) -> bool {
        ctx.pin(self.cs_n) == LogicLevel::Low
            && ctx.pin(self.oe_n) == LogicLevel::Low
    }
}

impl Chip for Hm62256 {
    fn on_event(
        &mut self,
        pin: PinId,
        ctx: &mut dyn ChipContext,
    ) -> Result<(), SimError> {
        let we_n_now = ctx.pin(self.we_n);

        // Write path: WE_N falling edge with CS_N LOW samples data
        // and latches it. Drives the new value back onto the bus
        // (matches real SRAM once WE_N releases).
        if ctx.pin(self.cs_n) == LogicLevel::Low
            && self.last_we_n == LogicLevel::High
            && we_n_now == LogicLevel::Low
            && pin == self.we_n
        {
            let addr = self.read_address(ctx);
            let word = self.read_data_bus(ctx);
            self.storage[addr as usize] = word;
            self.drive_data(ctx, word, self.t_we_ns)?;
            self.last_we_n = we_n_now;
            return Ok(());
        }
        self.last_we_n = we_n_now;

        // Read path: drive the addressed word when selected and
        // output-enabled; otherwise quiesce to LOW (simulation has no
        // high-Z — the surrounding multiplexer is the real gate).
        if self.is_outputting(ctx) {
            let addr = self.read_address(ctx);
            let word = self.storage[addr as usize];
            self.drive_data(ctx, word, self.t_aa_ns)?;
        } else {
            self.drive_data(ctx, 0, self.t_aa_ns)?;
        }

        Ok(())
    }

    fn initialize(&mut self, ctx: &mut dyn ChipContext) -> Result<(), SimError> {
        self.last_we_n = ctx.pin(self.we_n);
        if self.is_outputting(ctx) {
            let addr = self.read_address(ctx);
            let word = self.storage[addr as usize];
            self.drive_data(ctx, word, self.t_aa_ns)?;
        } else {
            self.drive_data(ctx, 0, self.t_aa_ns)?;
        }
        Ok(())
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
        f(self.we_n)?;
        // Data lines are inputs during writes.
        for &p in self.d.iter() {
            f(p)?;
        }
        Ok(())
    }
}

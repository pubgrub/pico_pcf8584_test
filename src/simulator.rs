#![allow(dead_code)]

use crate::chip::{AnyChip, Chip, ChipContext};
use crate::types::{
    ChipId, Event, LogicLevel, MAX_CHIPS, MAX_EVENTS, MAX_FANOUT, MAX_PINS,
    PinId, PinState, SimError, TimeNs,
};

use heapless::binary_heap::{BinaryHeap, Min};
use heapless::Vec;

pub struct Simulator {
    pub now: TimeNs,
    seq_counter: u32,
    pins: [PinState; MAX_PINS],
    events: BinaryHeap<Event, Min, MAX_EVENTS>,
    pub max_queue_depth: usize,

    /// Time-scale knob: how many real-time milliseconds elapse per simulated
    /// nanosecond. Set with `set_time_scale`. Default of 1 matches the
    /// previous `REAL_MS_PER_SIM_NS = 1` policy from `circuits.rs`.
    real_ms_per_sim_ns: u64,

    /// Trait-based chip storage. Every chip kind (gates, flip-flops, counters,
    /// muxes) lives here and is dispatched uniformly through `AnyChip`.
    pub(crate) chips: Vec<AnyChip, MAX_CHIPS>,
    chip_fanout: [Vec<ChipId, MAX_FANOUT>; MAX_PINS],
}

impl Simulator {
    pub const fn new() -> Self {
        Self {
            now: 0,
            seq_counter: 0,
            pins: [const { PinState::new() }; MAX_PINS],
            events: BinaryHeap::new(),
            max_queue_depth: 0,
            real_ms_per_sim_ns: 1,
            chips: Vec::new(),
            chip_fanout: [const { Vec::new() }; MAX_PINS],
        }
    }

    /// Configure the real-time → sim-time ratio. Must be nonzero; callers
    /// passing 0 get the default of 1 (no change).
    pub fn set_time_scale(&mut self, real_ms_per_sim_ns: u64) {
        self.real_ms_per_sim_ns = real_ms_per_sim_ns.max(1);
    }

    /// Convert elapsed real-time milliseconds into the simulator's target
    /// time in nanoseconds, using the configured time scale.
    #[inline]
    pub fn target_for_elapsed_ms(&self, elapsed_ms: u64) -> TimeNs {
        elapsed_ms / self.real_ms_per_sim_ns
    }

    /// Advance the simulation up to the sim-time target derived from the
    /// given real-time elapsed milliseconds. Equivalent to
    /// `run_until(self.target_for_elapsed_ms(elapsed_ms))`.
    pub fn run_to_real_elapsed(&mut self, elapsed_ms: u64) -> Result<(), SimError> {
        let target = self.target_for_elapsed_ms(elapsed_ms);
        self.run_until(target)
    }

    #[inline]
    pub fn pin(&self, id: PinId) -> LogicLevel {
        self.pins[id].current
    }

    #[inline]
    pub fn prev_pin(&self, id: PinId) -> LogicLevel {
        self.pins[id].previous
    }

    #[inline]
    pub fn is_rising_edge(&self, id: PinId) -> bool {
        self.prev_pin(id) == LogicLevel::Low && self.pin(id) == LogicLevel::High
    }

    pub fn set_pin_immediate(&mut self, id: PinId, value: LogicLevel) -> Result<(), SimError> {
        if id >= MAX_PINS {
            return Err(SimError::InvalidPin);
        }

        let state = &mut self.pins[id];
        state.previous = state.current;
        state.current = value;
        Ok(())
    }

    /// Generic chip registration. Replaces the per-type `add_*` builders.
    ///
    /// Validates every input pin the chip advertises (via
    /// `Chip::for_each_input_pin`), inserts the chip into the chip vec,
    /// and registers its fanout entries in one pass.
    pub fn add_chip<C>(&mut self, chip: C) -> Result<ChipId, SimError>
    where
        C: Into<AnyChip>,
    {
        let any = chip.into();

        // First pass: validate every input pin id without mutating state
        // beyond the to-be-inserted chip's intended index.
        any.for_each_input_pin(&mut |pin| {
            if pin >= MAX_PINS {
                Err(SimError::InvalidPin)
            } else {
                Ok(())
            }
        })?;

        let id = self.chips.len();
        self.chips.push(any).map_err(|_| SimError::ChipListFull)?;

        // Second pass: register fanout. If this fails the chip is already
        // in the vec; that is fine — partial fanout is harmless for an
        // unreachable chip and the error propagates to the caller.
        let chips = &self.chips;
        let fanout = &mut self.chip_fanout;
        chips[id].for_each_input_pin(&mut |pin| {
            fanout[pin].push(id).map_err(|_| SimError::FanoutFull)
        })?;

        Ok(id)
    }

    pub fn schedule_abs(
        &mut self,
        time: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError> {
        if pin >= MAX_PINS {
            return Err(SimError::InvalidPin);
        }

        let evt = Event {
            time,
            pin,
            value,
            seq: self.seq_counter,
        };

        self.seq_counter = self.seq_counter.wrapping_add(1);
        self.events.push(evt).map_err(|_| SimError::EventQueueFull)?;
        
        let current_len = self.events.len();
        if current_len > self.max_queue_depth {
            self.max_queue_depth = current_len;
        }
        Ok(())
    }

    pub fn schedule_rel(
        &mut self,
        delay_ns: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError> {
        self.schedule_abs(self.now.saturating_add(delay_ns), pin, value)
    }

    pub fn run_until(&mut self, target_time: TimeNs) -> Result<(), SimError> {
        loop {
            let Some(next) = self.events.peek() else {
                break;
            };

            if next.time > target_time {
                break;
            }

            let event = self.events.pop().expect("peek said some, pop must succeed");
            self.now = event.time;

            // Überlaufschutz für das Transport-Delay-Modell der Gatter:
            // Da Gatter stur jede neue Auswertung in die Zukunft einplanen, 
            // fangen wir redundante Zustandswechsel (0-ns "Geisterflanken") hier ab, 
            // bevor sie das physische Netz verändern.
            if self.pin(event.pin) == event.value {
                continue;
            }

            self.apply_event(event.pin, event.value)?;
        }

        self.now = target_time;
        Ok(())
    }

    fn evaluate_chip(&mut self, chip_id: ChipId, pin: PinId) -> Result<(), SimError> {
        let mut chip = self.chips[chip_id];
        chip.on_event(pin, self)?;
        self.chips[chip_id] = chip;
        Ok(())
    }

    fn apply_event(&mut self, pin: PinId, value: LogicLevel) -> Result<(), SimError> {
        let state = &mut self.pins[pin];
        state.previous = state.current;
        state.current = value;

        let any_chip_count = self.chip_fanout[pin].len();
        for idx in 0..any_chip_count {
            let chip_id = self.chip_fanout[pin][idx];
            self.evaluate_chip(chip_id, pin)?;
        }

        Ok(())
    }

    fn schedule_if_changed_abs(
        &mut self,
        time: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError> {
        if self.pin(pin) != value {
            self.schedule_abs(time, pin, value)?;
        }
        Ok(())
    }

    pub fn initialize_chips(&mut self) -> Result<(), SimError> {
        for id in 0..self.chips.len() {
            let mut chip = self.chips[id];
            chip.initialize(self)?;
            self.chips[id] = chip;
        }
        Ok(())
    }

}

impl ChipContext for Simulator {
    fn pin(&self, id: PinId) -> LogicLevel {
        Simulator::pin(self, id)
    }

    fn now(&self) -> TimeNs {
        self.now
    }

    fn schedule_abs(
        &mut self,
        time: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError> {
        Simulator::schedule_abs(self, time, pin, value)
    }

    fn schedule_rel(
        &mut self,
        delay_ns: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError> {
        Simulator::schedule_rel(self, delay_ns, pin, value)
    }
}
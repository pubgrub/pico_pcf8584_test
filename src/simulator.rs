#![allow(dead_code)]

use crate::{
    chip::{AnyChip, Chip, ChipContext},
    chips::{Hc157, Hc393Section, Hc4017, Hc74},
    gates::Gate,
    types::{
        ChipId, Counter393Id, Counter4017Id, Event, FfId, GateId, Mux157Id,
        LogicLevel, MAX_CHIPS, MAX_EVENTS, MAX_FANOUT, MAX_FFS, MAX_GATES,
        MAX_GATE_INPUTS, MAX_PINS, MAX_393, MAX_4017, MAX_157,
        PinId, PinState, SimError, TimeNs,
    },
};

use heapless::binary_heap::{BinaryHeap, Min};
use heapless::Vec;

pub struct Simulator {
    pub now: TimeNs,
    seq_counter: u32,
    pins: [PinState; MAX_PINS],
    gates: Vec<Gate, MAX_GATES>,
    fanout: [Vec<GateId, MAX_FANOUT>; MAX_PINS],
    events: BinaryHeap<Event, Min, MAX_EVENTS>,
    ffs: Vec<Hc74, MAX_FFS>,
    ff_fanout: [Vec<FfId, MAX_FANOUT>; MAX_PINS],
    counters393: Vec<Hc393Section, MAX_393>,
    counter393_fanout: [Vec<Counter393Id, MAX_FANOUT>; MAX_PINS],
    counters4017: Vec<Hc4017, MAX_4017>,
    counter4017_fanout: [Vec<Counter4017Id, MAX_FANOUT>; MAX_PINS],
    muxes157: Vec<Hc157, MAX_157>,
    mux157_fanout: [Vec<Mux157Id, MAX_FANOUT>; MAX_PINS],

    /// Trait-based chip storage. Populated alongside the typed Vecs above
    /// during the Step 3 migration; the engine will switch dispatch to
    /// this once every chip type implements `Chip`.
    pub(crate) chips: Vec<AnyChip, MAX_CHIPS>,
    chip_fanout: [Vec<ChipId, MAX_FANOUT>; MAX_PINS],
}

impl Simulator {
    pub fn new() -> Self {
        Self {
            now: 0,
            seq_counter: 0,
            pins: [const { PinState::new() }; MAX_PINS],
            gates: Vec::new(),
            fanout: [const { Vec::new() }; MAX_PINS],
            events: BinaryHeap::new(),
            ffs: Vec::new(),
            ff_fanout: [const { Vec::new() }; MAX_PINS],
            counters393: Vec::new(),
            counter393_fanout: [const { Vec::new() }; MAX_PINS],
            counters4017: Vec::new(),
            counter4017_fanout: [const { Vec::new() }; MAX_PINS],
            muxes157: Vec::new(),
            mux157_fanout: [const { Vec::new() }; MAX_PINS],
            chips: Vec::new(),
            chip_fanout: [const { Vec::new() }; MAX_PINS],
        }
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

    pub fn add_gate(&mut self, gate: Gate) -> Result<GateId, SimError> {
        if gate.output >= MAX_PINS {
            return Err(SimError::InvalidPin);
        }

        for idx in 0..gate.input_count {
            if gate.inputs[idx] >= MAX_PINS {
                return Err(SimError::InvalidPin);
            }
        }

        let gate_id = self.gates.len();
        self.gates.push(gate).map_err(|_| SimError::GateListFull)?;

        for idx in 0..gate.input_count {
            self.fanout[gate.inputs[idx]]
                .push(gate_id)
                .map_err(|_| SimError::FanoutFull)?;
        }

        Ok(gate_id)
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
        self.events.push(evt).map_err(|_| SimError::EventQueueFull)
    }

    pub fn schedule_rel(
        &mut self,
        delay_ns: TimeNs,
        pin: PinId,
        value: LogicLevel,
    ) -> Result<(), SimError> {
        self.schedule_abs(self.now.saturating_add(delay_ns), pin, value)
    }

    pub fn initialize_combinational(&mut self) -> Result<(), SimError> {
        for i in 0..self.gates.len() {
            self.evaluate_gate(i)?;
        }
        Ok(())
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

        let dependent_count = self.fanout[pin].len();
        for idx in 0..dependent_count {
            let gate_id = self.fanout[pin][idx];
            self.evaluate_gate(gate_id)?;
        }

        let ff_count = self.ff_fanout[pin].len();
        for idx in 0..ff_count {
            let ff_id = self.ff_fanout[pin][idx];
            self.evaluate_hc74(ff_id)?;
        }

        let counter_count = self.counter393_fanout[pin].len();
        for idx in 0..counter_count {
            let counter_id = self.counter393_fanout[pin][idx];
            self.evaluate_hc393(counter_id)?;
        }

        let counter4017_count = self.counter4017_fanout[pin].len();
        for idx in 0..counter4017_count {
            let counter_id = self.counter4017_fanout[pin][idx];
            self.evaluate_hc4017(counter_id)?;
        }

        let mux157_count = self.mux157_fanout[pin].len();
        for idx in 0..mux157_count {
            let mux_id = self.mux157_fanout[pin][idx];
            self.evaluate_hc157(mux_id)?;
        }

        Ok(())
    }

    fn evaluate_gate(&mut self, gate_id: GateId) -> Result<(), SimError> {
        let gate = self.gates[gate_id];
        let mut input_values = [LogicLevel::Low; MAX_GATE_INPUTS];

        for idx in 0..gate.input_count {
            input_values[idx] = self.pin(gate.inputs[idx]);
        }

        let new_value = gate.kind.eval(&input_values[..gate.input_count]);
        let old_value = self.pin(gate.output);

        if new_value != old_value {
            self.schedule_rel(gate.delay_ns, gate.output, new_value)?;
        }

        Ok(())
    }

    pub fn add_hc74(&mut self, ff: Hc74) -> Result<FfId, SimError> {
        for pin in [ff.d, ff.clk, ff.pre_n, ff.clr_n, ff.q, ff.qn] {
            if pin >= MAX_PINS {
                return Err(SimError::InvalidPin);
            }
        }

        let ff_id = self.ffs.len();
        self.ffs.push(ff).map_err(|_| SimError::GateListFull)?;

        for pin in [self.ffs[ff_id].d, self.ffs[ff_id].clk, self.ffs[ff_id].pre_n, self.ffs[ff_id].clr_n] {
            self.ff_fanout[pin]
                .push(ff_id)
                .map_err(|_| SimError::FanoutFull)?;
        }

        Ok(ff_id)
    }

    pub fn initialize_sequential(&mut self) -> Result<(), SimError> {
        for ff_id in 0..self.ffs.len() {
            self.evaluate_hc74(ff_id)?;
            self.ffs[ff_id].last_clk = self.pin(self.ffs[ff_id].clk);
        }
        Ok(())
    }

    fn evaluate_hc74(&mut self, ff_id: FfId) -> Result<(), SimError> {
        let ff = self.ffs[ff_id];

        let d = self.pin(ff.d);
        let clk = self.pin(ff.clk);
        let pre_n = self.pin(ff.pre_n);
        let clr_n = self.pin(ff.clr_n);

        if pre_n == LogicLevel::Low && clr_n == LogicLevel::Low {
            self.schedule_rel(ff.async_to_q_ns, ff.q, LogicLevel::High)?;
            self.schedule_rel(ff.async_to_q_ns, ff.qn, LogicLevel::High)?;
        } else if clr_n == LogicLevel::Low {
            self.schedule_rel(ff.async_to_q_ns, ff.q, LogicLevel::Low)?;
            self.schedule_rel(ff.async_to_q_ns, ff.qn, LogicLevel::High)?;
        } else if pre_n == LogicLevel::Low {
            self.schedule_rel(ff.async_to_q_ns, ff.q, LogicLevel::High)?;
            self.schedule_rel(ff.async_to_q_ns, ff.qn, LogicLevel::Low)?;
        } else {
            let rising_edge = ff.last_clk == LogicLevel::Low && clk == LogicLevel::High;
            if rising_edge {
                self.schedule_rel(ff.clk_to_q_ns, ff.q, d)?;
                self.schedule_rel(ff.clk_to_q_ns, ff.qn, d.not())?;
            }
        }

        self.ffs[ff_id].last_clk = clk;
        Ok(())
    }

    pub fn add_hc393_section(
        &mut self,
        counter: Hc393Section,
    ) -> Result<Counter393Id, SimError> {
        for pin in [
            counter.clk,
            counter.mr,
            counter.q0,
            counter.q1,
            counter.q2,
            counter.q3,
        ] {
            if pin >= MAX_PINS {
                return Err(SimError::InvalidPin);
            }
        }

        let id = self.counters393.len();
        self.counters393
            .push(counter)
            .map_err(|_| SimError::CounterListFull)?;

        self.counter393_fanout[self.counters393[id].clk]
            .push(id)
            .map_err(|_| SimError::FanoutFull)?;

        self.counter393_fanout[self.counters393[id].mr]
            .push(id)
            .map_err(|_| SimError::FanoutFull)?;

        Ok(id)
    }

    pub fn initialize_393(&mut self) -> Result<(), SimError> {
        for id in 0..self.counters393.len() {
            let c = self.counters393[id];
            self.counters393[id].last_clk = self.pin(c.clk);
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

    fn evaluate_hc393(&mut self, id: Counter393Id) -> Result<(), SimError> {
        let c = self.counters393[id];

        let clk = self.pin(c.clk);
        let mr = self.pin(c.mr);

        if mr == LogicLevel::High {
            self.schedule_rel(c.clk_to_q_ns, c.q0, LogicLevel::Low)?;
            self.schedule_rel(c.clk_to_q_ns, c.q1, LogicLevel::Low)?;
            self.schedule_rel(c.clk_to_q_ns, c.q2, LogicLevel::Low)?;
            self.schedule_rel(c.clk_to_q_ns, c.q3, LogicLevel::Low)?;
            self.counters393[id].last_clk = clk;
            return Ok(());
        }

        let falling_edge = c.last_clk == LogicLevel::High && clk == LogicLevel::Low;
        self.counters393[id].last_clk = clk;

        if !falling_edge {
            return Ok(());
        }

        let q0_old = self.pin(c.q0);
        let q1_old = self.pin(c.q1);
        let q2_old = self.pin(c.q2);
        let q3_old = self.pin(c.q3);

        let t0 = self.now.saturating_add(c.clk_to_q_ns);
        let q0_new = q0_old.not();
        self.schedule_if_changed_abs(t0, c.q0, q0_new)?;

        let carry0 = q0_old == LogicLevel::High && q0_new == LogicLevel::Low;
        if !carry0 {
            return Ok(());
        }

        let t1 = t0.saturating_add(c.ripple_q_ns);
        let q1_new = q1_old.not();
        self.schedule_if_changed_abs(t1, c.q1, q1_new)?;

        let carry1 = q1_old == LogicLevel::High && q1_new == LogicLevel::Low;
        if !carry1 {
            return Ok(());
        }

        let t2 = t1.saturating_add(c.ripple_q_ns);
        let q2_new = q2_old.not();
        self.schedule_if_changed_abs(t2, c.q2, q2_new)?;

        let carry2 = q2_old == LogicLevel::High && q2_new == LogicLevel::Low;
        if !carry2 {
            return Ok(());
        }

        let t3 = t2.saturating_add(c.ripple_q_ns);
        let q3_new = q3_old.not();
        self.schedule_if_changed_abs(t3, c.q3, q3_new)?;

        Ok(())
    }

    pub fn add_hc4017(&mut self, counter: Hc4017) -> Result<Counter4017Id, SimError> {
        for pin in [counter.clk, counter.cken, counter.mr, counter.cout] {
            if pin >= MAX_PINS {
                return Err(SimError::InvalidPin);
            }
        }

        for idx in 0..10 {
            if counter.q[idx] >= MAX_PINS {
                return Err(SimError::InvalidPin);
            }
        }

        let id = self.counters4017.len();
        self.counters4017
            .push(counter)
            .map_err(|_| SimError::Counter4017ListFull)?;

        for pin in [
            self.counters4017[id].clk,
            self.counters4017[id].cken,
            self.counters4017[id].mr,
        ] {
            self.counter4017_fanout[pin]
                .push(id)
                .map_err(|_| SimError::FanoutFull)?;
        }

        Ok(id)
    }

    pub fn initialize_4017(&mut self) -> Result<(), SimError> {
        for id in 0..self.counters4017.len() {
            self.force_4017_outputs(id, 0)?;
            let clk = self.pin(self.counters4017[id].clk);
            self.counters4017[id].last_clk = clk;
            self.counters4017[id].state = 0;
        }
        Ok(())
    }

    fn force_4017_outputs(&mut self, id: Counter4017Id, state: u8) -> Result<(), SimError> {
        let c = self.counters4017[id];

        for idx in 0..10 {
            let level = if idx as u8 == state {
                LogicLevel::High
            } else {
                LogicLevel::Low
            };
            self.schedule_rel(c.reset_to_q_ns, c.q[idx], level)?;
        }

        let cout_level = if state < 5 {
            LogicLevel::Low
        } else {
            LogicLevel::High
        };
        self.schedule_rel(c.reset_to_cout_ns, c.cout, cout_level)?;

        Ok(())
    }

    fn step_4017_outputs(&mut self, id: Counter4017Id, old_state: u8, new_state: u8) -> Result<(), SimError> {
        let c = self.counters4017[id];

        self.schedule_rel(c.clk_to_q_ns, c.q[old_state as usize], LogicLevel::Low)?;
        self.schedule_rel(c.clk_to_q_ns, c.q[new_state as usize], LogicLevel::High)?;

        let old_cout = if old_state < 5 { LogicLevel::Low } else { LogicLevel::High };
        let new_cout = if new_state < 5 { LogicLevel::Low } else { LogicLevel::High };

        if old_cout != new_cout {
            self.schedule_rel(c.clk_to_cout_ns, c.cout, new_cout)?;
        }

        Ok(())
    }

    fn evaluate_hc4017(&mut self, id: Counter4017Id) -> Result<(), SimError> {
        let c = self.counters4017[id];

        let clk = self.pin(c.clk);
        let cken = self.pin(c.cken);
        let mr = self.pin(c.mr);

        if mr == LogicLevel::High {
            self.counters4017[id].state = 0;
            self.counters4017[id].last_clk = clk;
            self.force_4017_outputs(id, 0)?;
            return Ok(());
        }

        let rising_edge = c.last_clk == LogicLevel::Low && clk == LogicLevel::High;
        self.counters4017[id].last_clk = clk;

        if !rising_edge {
            return Ok(());
        }

        if cken == LogicLevel::High {
            return Ok(());
        }

        let old_state = self.counters4017[id].state;
        let new_state = if old_state >= 9 { 0 } else { old_state + 1 };

        self.counters4017[id].state = new_state;
        self.step_4017_outputs(id, old_state, new_state)?;

        Ok(())
    }

    pub fn add_hc157(&mut self, mux: Hc157) -> Result<Mux157Id, SimError> {
        if mux.enable_n >= MAX_PINS || mux.select >= MAX_PINS {
            return Err(SimError::InvalidPin);
        }

        for idx in 0..4 {
            if mux.a[idx] >= MAX_PINS || mux.b[idx] >= MAX_PINS || mux.y[idx] >= MAX_PINS {
                return Err(SimError::InvalidPin);
            }
        }

        let id = self.muxes157.len();
        self.muxes157.push(mux).map_err(|_| SimError::Mux157ListFull)?;

        self.mux157_fanout[self.muxes157[id].enable_n]
            .push(id)
            .map_err(|_| SimError::FanoutFull)?;

        self.mux157_fanout[self.muxes157[id].select]
            .push(id)
            .map_err(|_| SimError::FanoutFull)?;

        for idx in 0..4 {
            self.mux157_fanout[self.muxes157[id].a[idx]]
                .push(id)
                .map_err(|_| SimError::FanoutFull)?;

            self.mux157_fanout[self.muxes157[id].b[idx]]
                .push(id)
                .map_err(|_| SimError::FanoutFull)?;
        }

        Ok(id)
    }

    pub fn initialize_157(&mut self) -> Result<(), SimError> {
        for id in 0..self.muxes157.len() {
            self.evaluate_hc157(id)?;
        }
        Ok(())
    }

    fn evaluate_hc157(&mut self, id: Mux157Id) -> Result<(), SimError> {
        let mux = self.muxes157[id];

        let enable_n = self.pin(mux.enable_n);
        let select = self.pin(mux.select);

        for idx in 0..4 {
            let old_y = self.pin(mux.y[idx]);

            let (new_y, delay_ns) = if enable_n == LogicLevel::High {
                (LogicLevel::Low, mux.enable_to_y_ns)
            } else {
                let selected = if select == LogicLevel::Low {
                    self.pin(mux.a[idx])
                } else {
                    self.pin(mux.b[idx])
                };

                let delay = mux.data_to_y_ns.max(mux.select_to_y_ns);
                (selected, delay)
            };

            if new_y != old_y {
                self.schedule_rel(delay_ns, mux.y[idx], new_y)?;
            }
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
#![no_std]
#![no_main]

use core::cmp::Ordering;
use defmt::{error, info};
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_time::{Instant, Timer};
use heapless::binary_heap::{BinaryHeap, Min};
use heapless::Vec;
use panic_probe as _;

pub type TimeNs = u64;
pub type PinId = usize;
pub type GateId = usize;
pub type FfId = usize;
pub type Counter393Id = usize;
pub type Counter4017Id = usize;

pub const MAX_PINS: usize = 64;
pub const MAX_GATES: usize = 32;
pub const MAX_EVENTS: usize = 256;
pub const MAX_FANOUT: usize = 8;
pub const MAX_GATE_INPUTS: usize = 4;
pub const MAX_FFS: usize = 8;
pub const MAX_393: usize = 4;
pub const MAX_4017: usize = 4;

// ============================================================
// Zentrale Timing-Konstanten für die Simulation
// Annahme: typische 74HC-Werte bei ca. 5 V
// ============================================================

// ---------- Allgemeine Gatter ----------
pub const DELAY_WIRE_NS: TimeNs = 1;
pub const DELAY_NOT_NS: TimeNs = 8;
pub const DELAY_AND2_NS: TimeNs = 10;
pub const DELAY_OR2_NS: TimeNs = 10;
pub const DELAY_NAND2_NS: TimeNs = 10;
pub const DELAY_NAND4_NS: TimeNs = 10;
pub const DELAY_NOR2_NS: TimeNs = 10;
pub const DELAY_XOR2_NS: TimeNs = 12;

// ---------- 74HC74 ----------
pub const HC74_CLK_TO_Q_NS: TimeNs = 14;
pub const HC74_PRE_TO_Q_NS: TimeNs = 15;
pub const HC74_CLR_TO_Q_NS: TimeNs = 16;

// Falls du im Code nur einen gemeinsamen Async-Wert verwenden willst:
pub const HC74_ASYNC_TO_Q_NS: TimeNs = 16;

// Optionale Timing-Konstanten für spätere Prüfungen
pub const HC74_MIN_CLOCK_PULSE_NS: TimeNs = 20;
pub const HC74_MIN_ASYNC_PULSE_NS: TimeNs = 20;
pub const HC74_SETUP_D_TO_CLK_NS: TimeNs = 15;
pub const HC74_HOLD_D_TO_CLK_NS: TimeNs = 3;
pub const HC74_RECOVERY_ASYNC_TO_CLK_NS: TimeNs = 8;

// ---------- 74HC393 ----------
pub const HC393_CLK_TO_Q0_NS: TimeNs = 12;

// Da der 74HC393 ein Ripple-Counter ist, kannst du die Folgestufen
// gestaffelt modellieren. Praktisch als interne Zusatzverzögerung:
pub const HC393_RIPPLE_STAGE_NS: TimeNs = 12;

// Asynchroner Master-Reset -> Qn
pub const HC393_RESET_TO_Q_NS: TimeNs = 11;

// Optional für spätere Timingchecks
pub const HC393_MIN_CLOCK_PULSE_NS: TimeNs = 16;
pub const HC393_MIN_RESET_PULSE_NS: TimeNs = 16;
pub const HC393_RECOVERY_RESET_TO_CLK_NS: TimeNs = 9;

// ---------- ROM ----------
pub const ROM_T_ACC_NS: TimeNs = 100;        // Adresse -> Daten gültig
pub const ROM_T_OE_NS: TimeNs = 100;         // optional, falls OE modelliert wird

// ---------- RAM ----------
pub const RAM_T_ACC_NS: TimeNs = 100;        // Adresse -> Daten gültig
pub const RAM_T_OE_NS: TimeNs = 100;         // optional, falls OE modelliert wird
pub const RAM_T_WE_NS: TimeNs = 100;         // minimale Write-Enable-Dauer
pub const RAM_T_WRITE_DONE_NS: TimeNs = 100; // Schreibvorgang abgeschlossen

// ---------- Allgemeine Defaults ----------
pub const HC_DEFAULT_FAST_GATE_NS: TimeNs = 8;
pub const HC_DEFAULT_STD_GATE_NS: TimeNs = 10;
pub const HC_DEFAULT_SLOW_GATE_NS: TimeNs = 15;
pub const HC_DEFAULT_SEQ_NS: TimeNs = 16;
pub const MEMORY_DEFAULT_ACC_NS: TimeNs = 100;

// ---------- 74HC4017 ----------
pub const HC4017_CLK_TO_Q_NS: TimeNs = 25;
pub const HC4017_CLK_TO_COUT_NS: TimeNs = 25;
pub const HC4017_RESET_TO_Q_NS: TimeNs = 25;
pub const HC4017_RESET_TO_COUT_NS: TimeNs = 25;

// Optional für spätere Timingprüfungen
pub const HC4017_MIN_CLOCK_PULSE_NS: TimeNs = 15;
pub const HC4017_MIN_RESET_PULSE_NS: TimeNs = 15;
pub const HC4017_CKEN_SETUP_NS: TimeNs = 10;
pub const HC4017_CKEN_HOLD_NS: TimeNs = 15;
pub const HC4017_RESET_REMOVAL_NS: TimeNs = 15;

// Logic Level
// 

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
//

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

// GateKind
//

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

// Gate
//

#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub kind: GateKind,
    pub delay_ns: TimeNs,
    pub inputs: [PinId; MAX_GATE_INPUTS],
    pub input_count: usize,
    pub output: PinId,
}

impl Gate {
    pub const fn new1(kind: GateKind, delay_ns: TimeNs, in0: PinId, output: PinId) -> Self {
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
        in0: PinId,
        in1: PinId,
        output: PinId,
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
        in0: PinId,
        in1: PinId,
        in2: PinId,
        in3: PinId,
        output: PinId,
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


// PinState
//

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

//HC74 Flip-Flop
//

#[derive(Clone, Copy, Debug)]
pub struct Hc74 {
    pub d: PinId,
    pub clk: PinId,
    pub pre_n: PinId,
    pub clr_n: PinId,
    pub q: PinId,
    pub qn: PinId,
    pub clk_to_q_ns: TimeNs,
    pub async_to_q_ns: TimeNs,
    pub last_clk: LogicLevel,
}

impl Hc74 {
    pub const fn new(
        d: PinId,
        clk: PinId,
        pre_n: PinId,
        clr_n: PinId,
        q: PinId,
        qn: PinId,
        clk_to_q_ns: TimeNs,
        async_to_q_ns: TimeNs,
    ) -> Self {
        Self {
            d,
            clk,
            pre_n,
            clr_n,
            q,
            qn,
            clk_to_q_ns,
            async_to_q_ns,
            last_clk: LogicLevel::Low,
        }
    }
}

// HC393 Counter
//

#[derive(Clone, Copy, Debug)]
pub struct Hc393Section {
    pub clk: PinId,
    pub mr: PinId,
    pub q0: PinId,
    pub q1: PinId,
    pub q2: PinId,
    pub q3: PinId,

    pub clk_to_q_ns: TimeNs,
    pub ripple_q_ns: TimeNs,

    pub last_clk: LogicLevel,
}

impl Hc393Section {
    pub const fn new(
        clk: PinId,
        mr: PinId,
        q0: PinId,
        q1: PinId,
        q2: PinId,
        q3: PinId,
        clk_to_q_ns: TimeNs,
        ripple_q_ns: TimeNs,
    ) -> Self {
        Self {
            clk,
            mr,
            q0,
            q1,
            q2,
            q3,
            clk_to_q_ns,
            ripple_q_ns,
            last_clk: LogicLevel::Low,
        }
    }
}

// HC4017 Decade Counter
//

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
}

// SimError
//

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimError {
    GateListFull,
    EventQueueFull,
    FanoutFull,
    InvalidPin,
    CounterListFull,
    Counter4017ListFull,
}

// Simulator
//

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

    fn apply_event(&mut self, pin: PinId, value: LogicLevel) -> Result<(), SimError> {
        let state = &mut self.pins[pin];
        state.previous = state.current;
        state.current = value;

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

        // Asynchroner Reset, aktiv HIGH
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

        // COUT active LOW
        // Für Kaskadierung genügt hier ein vereinfachtes Modell:
        // state 0..4 => LOW, state 5..9 => HIGH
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

        // Clock inhibit: HIGH = gesperrt
        if cken == LogicLevel::High {
            return Ok(());
        }

        let old_state = self.counters4017[id].state;
        let new_state = if old_state >= 9 { 0 } else { old_state + 1 };

        self.counters4017[id].state = new_state;
        self.step_4017_outputs(id, old_state, new_state)?;

        Ok(())
    }
}

// Simulator-Pinbelegung
const PIN_A: PinId = 0;
const PIN_B: PinId = 1;
const PIN_OR_OUT: PinId = 2;

// 1 ns Simulation = 100 ms Echtzeit
const REAL_MS_PER_SIM_NS: u64 = 100;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    info!("Starte Logik-Simulator auf dem Pico");

    // Taster gegen GND, daher Pull-Up und active-low
    let input_button_a = Input::new(p.PIN_14, Pull::Up);
    let input_button_b = Input::new(p.PIN_15, Pull::Up);

    // Onboard LED
    let mut led_out = Output::new(p.PIN_25, Level::Low);

    let mut sim = Simulator::new();

    if sim.add_gate(Gate::new2(GateKind::Or2, 10, PIN_A, PIN_B, PIN_OR_OUT)).is_err() {
        error!("Konnte OR-Gatter nicht anlegen");
        panic!("sim add_gate failed");
    }

    if sim.set_pin_immediate(PIN_A, LogicLevel::Low).is_err() {
        error!("Konnte PIN_A nicht initialisieren");
        panic!("sim set_pin_immediate failed");
    }

    if sim.set_pin_immediate(PIN_B, LogicLevel::Low).is_err() {
        error!("Konnte PIN_B nicht initialisieren");
        panic!("sim set_pin_immediate failed");
    }

    if sim.initialize_combinational().is_err() {
        error!("Initialisierung der kombinatorischen Logik fehlgeschlagen");
        panic!("sim initialize_combinational failed");
    }

    let start_time = Instant::now();
    let mut last_hw_a = false;
    let mut last_hw_b = false;

    loop {
        let elapsed_ms: u64 = start_time.elapsed().as_millis() as u64;
        let target_sim_ns = elapsed_ms / REAL_MS_PER_SIM_NS;

        // active-low Taster: gedrückt => true
        let current_hw_a = input_button_a.is_low();
        let current_hw_b = input_button_b.is_low();

        if current_hw_a != last_hw_a {
            info!("Taster A geändert: {}", current_hw_a);
            if sim
                .schedule_abs(target_sim_ns, PIN_A, LogicLevel::from_bool(current_hw_a))
                .is_err()
            {
                error!("Eventqueue voll oder ungültiger Pin bei A");
                panic!("schedule_abs A failed");
            }
            last_hw_a = current_hw_a;
        }

        if current_hw_b != last_hw_b {
            info!("Taster B geändert: {}", current_hw_b);
            if sim
                .schedule_abs(target_sim_ns, PIN_B, LogicLevel::from_bool(current_hw_b))
                .is_err()
            {
                error!("Eventqueue voll oder ungültiger Pin bei B");
                panic!("schedule_abs B failed");
            }
            last_hw_b = current_hw_b;
        }

        if sim.run_until(target_sim_ns).is_err() {
            error!("Simulation fehlgeschlagen");
            panic!("run_until failed");
        }

        if sim.pin(PIN_OR_OUT).as_bool() {
            led_out.set_high();
        } else {
            led_out.set_low();
        }

        Timer::after_millis(10).await;
    }
}
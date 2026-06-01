#![allow(dead_code)]

//! Physical RP2040 IO and the GPIO ↔ simulator bridge.
//!
//! The board owns the GPIO peripherals and exposes:
//! - `BoardInputs` — owns input pins; polled by `board_input_task` which
//!   pushes net-level events onto `BOARD_EVENTS`.
//! - `BoardOutputs` — owns output pins; driven by the main loop based on
//!   simulator net state.
//! - `BOARD_EVENTS` — the bridge channel from board → simulator. Capacity
//!   8 per MIGRATION.md Q5/Q7.

use defmt::info;
use embassy_rp::{
    Peri,
    gpio::{Input, Level, Output, Pull},
    peripherals,
};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::Timer;

use crate::circuits::{
    NET_CLK, NET_CQ0, NET_CQ1, NET_CQ2, NET_CQ3,
    NET_INIT, NET_V_OUT, NET_PCF_PIN,
    NET_A0, NET_A1, NET_A2, NET_A3,
    NET_ROM_D, NET_RAM_D, NET_MUX_Y,
    NET_PCF_WR_N, NET_PCF_RESET_N, NET_MUX_SELECT
};
use crate::simulator::Simulator;
use crate::types::{LogicLevel, PinId};
use embassy_time::Instant;

/// One event from the board → simulator bridge: "net `net` should go to
/// `level` as soon as the simulator catches up." The simulator decides the
/// exact sim-time at which to schedule the change.
#[derive(Clone, Copy, Debug)]
pub struct BoardEvent {
    pub net: PinId,
    pub level: LogicLevel,
}

/// Channel capacity 8 — per MIGRATION.md Q5/Q7.
pub const BRIDGE_CHANNEL_CAPACITY: usize = 8;

/// Board → simulator bridge channel. `CriticalSectionRawMutex` is required
/// for sharing across Embassy tasks on Cortex-M.
pub static BOARD_EVENTS: Channel<
    CriticalSectionRawMutex,
    BoardEvent,
    BRIDGE_CHANNEL_CAPACITY,
> = Channel::new();

pub struct BoardInputs<'d> {
    init: Input<'d>,     // GP27
    v_out: Input<'d>,    // GP26
    pcf_pin: Input<'d>,  // GP16
}

pub struct BoardOutputs<'d> {
    led: Output<'d>,     // GP25 (Heartbeat)
    d0: Output<'d>,      // GP20 (MUX Y0)
    d1: Output<'d>,      // GP19 (MUX Y1)
    d2: Output<'d>,      // GP18 (MUX Y2)
    d3: Output<'d>,      // GP13 (MUX Y3)
    d4: Output<'d>,      // GP12 (MUX Y4)
    d5: Output<'d>,      // GP11 (MUX Y5)
    d6: Output<'d>,      // GP10 (MUX Y6)
    d7: Output<'d>,      // GP9  (MUX Y7)
    a0: Output<'d>,      // GP21 (MUX Y8)
    wr: Output<'d>,      // GP8  (Start Write Trigger -> HC74 CLK extern)
    reset: Output<'d>,   // GP7  (PCF RESET_N)
    clk: Output<'d>,     // GP6  (Systemtakt für Analyzer)
}

pub fn split_board<'d>(
    pin_25: Peri<'d, peripherals::PIN_25>, // Heartbeat LED
    pin_27: Peri<'d, peripherals::PIN_27>, // Init
    pin_26: Peri<'d, peripherals::PIN_26>, // V_Out
    pin_16: Peri<'d, peripherals::PIN_16>, // PCF_PIN
    pin_20: Peri<'d, peripherals::PIN_20>, // D0
    pin_19: Peri<'d, peripherals::PIN_19>, // D1
    pin_18: Peri<'d, peripherals::PIN_18>, // D2
    pin_13: Peri<'d, peripherals::PIN_13>, // D3
    pin_12: Peri<'d, peripherals::PIN_12>, // D4
    pin_11: Peri<'d, peripherals::PIN_11>, // D5
    pin_10: Peri<'d, peripherals::PIN_10>, // D6
    pin_9:  Peri<'d, peripherals::PIN_9>,  // D7
    pin_21: Peri<'d, peripherals::PIN_21>, // A0
    pin_8:  Peri<'d, peripherals::PIN_8>,  // WR_N
    pin_7:  Peri<'d, peripherals::PIN_7>,  // RESET_N
    pin_6:  Peri<'d, peripherals::PIN_6>,  // Clk
) -> (BoardInputs<'d>, BoardOutputs<'d>) {
    let inputs = BoardInputs {
        init: Input::new(pin_27, Pull::Down),
        v_out: Input::new(pin_26, Pull::Down),
        pcf_pin: Input::new(pin_16, Pull::Up),
    };
    let outputs = BoardOutputs {
        led: Output::new(pin_25, Level::Low),
        d0: Output::new(pin_20, Level::Low),
        d1: Output::new(pin_19, Level::Low),
        d2: Output::new(pin_18, Level::Low),
        d3: Output::new(pin_13, Level::Low),
        d4: Output::new(pin_12, Level::Low),
        d5: Output::new(pin_11, Level::Low),
        d6: Output::new(pin_10, Level::Low),
        d7: Output::new(pin_9, Level::Low),
        a0: Output::new(pin_21, Level::Low),
        wr: Output::new(pin_8, Level::High),
        reset: Output::new(pin_7, Level::High), // Startet auf HIGH für harte, sichtbare Flanke
        clk: Output::new(pin_6, Level::Low),
    };
    (inputs, outputs)
}

impl<'d> BoardInputs<'d> {
    #[inline]
    pub fn read_init(&self) -> bool {
        self.init.is_high()
    }

    #[inline]
    pub fn read_v_out(&self) -> bool {
        self.v_out.is_high()
    }

    #[inline]
    pub fn read_pcf_pin(&self) -> bool {
        self.pcf_pin.is_high()
    }
}

impl<'d> BoardOutputs<'d> {
    #[inline]
    pub fn set_led(&mut self, on: bool) {
        if on {
            self.led.set_high();
        } else {
            self.led.set_low();
        }
    }
}

/// Embassy task: polls board inputs and pushes net-level events onto
/// `BOARD_EVENTS`. Runs forever; never returns.
///
/// Translates physical button edges into simulator net events:
/// - Button A rising edge → `(NET_CLK, High)` followed by `(NET_CLK, Low)`
///   one event later (the simulator schedules them on consecutive sim-time
///   ticks).
/// - Button B level change → `(NET_RESET, new_level)`.
#[embassy_executor::task]
pub async fn board_input_task(inputs: BoardInputs<'static>) {
    let mut last_init = inputs.read_init();
    let mut last_v_out = inputs.read_v_out();
    let mut last_pcf = inputs.read_pcf_pin();
    
    let mut last_init_time = Instant::now();
    let mut last_v_out_time = Instant::now();

    let mut clk_level = false;
    let mut tick_count = 0;
    let sender = BOARD_EVENTS.sender();

    // [SIMULATION ONLY] Blindfleck-Fix: Wir senden beim Start direkt einmal die echten physikalischen Pegel
    // der Peripherie an den Simulator, damit Hard- und Software von Anfang an synchron sind.
    sender.send(BoardEvent { net: NET_INIT, level: LogicLevel::from_bool(last_init) }).await;
    sender.send(BoardEvent { net: NET_V_OUT, level: LogicLevel::from_bool(last_v_out) }).await;
    sender.send(BoardEvent { net: NET_PCF_PIN, level: LogicLevel::from_bool(last_pcf) }).await;

    loop {
        let now = Instant::now();
        let init = inputs.read_init();
        let v_out = inputs.read_v_out();
        let pcf = inputs.read_pcf_pin();

        // [SIMULATION ONLY] Software-Entprellung (Debouncing)
        // Reale Taster würden mechanisch federn. Auf der Platine ist hierfür ein HW-Debouncer
        // (RC-Glied + Schmitt-Trigger) nötig. In der Simulation ignorieren wir Wackler.
        if init != last_init && now.duration_since(last_init_time).as_millis() > 50 {
            info!("INIT (GP27) changed: {=bool}", init);
            sender.send(BoardEvent { net: NET_INIT, level: LogicLevel::from_bool(init) }).await;
            last_init = init;
            last_init_time = now;
        }

        if v_out != last_v_out && now.duration_since(last_v_out_time).as_millis() > 50 {
            info!("V_OUT (GP26) changed: {=bool}", v_out);
            sender.send(BoardEvent { net: NET_V_OUT, level: LogicLevel::from_bool(v_out) }).await;
            last_v_out = v_out;
            last_v_out_time = now;
        }

        if pcf != last_pcf {
            info!("PCF_PIN (GP16) changed: {=bool} (LOW=Ready)", pcf);
            sender.send(BoardEvent { net: NET_PCF_PIN, level: LogicLevel::from_bool(pcf) }).await;
            last_pcf = pcf;
        }

        tick_count += 1;
        // Jeden 25. Tick (25 * 5 ms = 125 ms) -> Clock toggle
        if tick_count >= 25 {
            tick_count = 0;
            clk_level = !clk_level;
            sender
                .send(BoardEvent { net: NET_CLK, level: LogicLevel::from_bool(clk_level) })
                .await;
        }

        Timer::after_millis(5).await;
    }
}

/// Embassy task: owns the `Simulator`, `BoardOutputs`, and the
/// `BOARD_EVENTS` receiver. Replaces the bespoke loop in `main.rs`.
///
/// On each 10 ms tick it (a) drains any pending board events into the
/// simulator, (b) advances sim-time to match wall-clock elapsed, (c)
/// mirrors `NET_Q0` to the heartbeat LED, and (d) logs 4017 state
/// transitions via `defmt`.
#[embassy_executor::task]
pub async fn simulator_task(
    sim: &'static mut Simulator,
    mut outputs: BoardOutputs<'static>,
) {
    let receiver = BOARD_EVENTS.receiver();

    // [SIMULATION ONLY] Software Power-On-Reset (POR) für den PCF8584
    // Auf der echten Platine muss das über ein analoges RC-Glied am PCF8584 gelöst werden.
    Timer::after_millis(50).await; // Kurz warten für stabiles Oszillogramm-HIGH
    info!("POR: Ziehe PCF-Reset (GP7) auf LOW -> Fallende Flanke!");
    outputs.reset.set_low();
    Timer::after_millis(200).await;
    outputs.reset.set_high();
    info!("POR: PCF-Reset freigegeben (HIGH). Starte Maschinen-Schleife.");

    let start = Instant::now();
    let mut last_state: u8 = u8::MAX;

    loop {
        let elapsed_ms: u64 = start.elapsed().as_millis() as u64;
        let target_ns = sim.target_for_elapsed_ms(elapsed_ms);

        // Drain pending board events into the simulator at
        // strictly-monotonically-increasing sim-times so a CLK
        // high/low pulse pair stays ordered.
        let mut offset: u64 = 0;
        while let Ok(event) = receiver.try_receive() {
            if sim
                .schedule_abs(
                    target_ns.saturating_add(offset),
                    event.net,
                    event.level,
                )
                .is_err()
            {
                defmt::error!("schedule_abs for board event failed");
                panic!("schedule_abs failed");
            }
            offset += 1;
        }

        if sim.run_to_real_elapsed(elapsed_ms).is_err() {
            defmt::error!("Simulation fehlgeschlagen");
            panic!("run_to_real_elapsed failed");
        }

        let q0 = sim.pin(NET_CQ0).as_bool();
        let q1 = sim.pin(NET_CQ1).as_bool();
        let q2 = sim.pin(NET_CQ2).as_bool();
        let q3 = sim.pin(NET_CQ3).as_bool();

        let current_state = if q0 { 0 } else if q1 { 1 } else if q2 { 2 } else if q3 { 3 } else { 255 };

        if current_state != last_state && current_state != 255 {
            if current_state == 0 {
                // In Phase 0 liegen die Adressen und Daten seit einem halben Takt sicher am Bus an
                let mut addr: u8 = 0;
                if sim.pin(NET_A0).as_bool() { addr |= 1 << 0; }
                if sim.pin(NET_A1).as_bool() { addr |= 1 << 1; }
                if sim.pin(NET_A2).as_bool() { addr |= 1 << 2; }
                if sim.pin(NET_A3).as_bool() { addr |= 1 << 3; }

                let mut rom_val: u16 = 0;
                let mut ram_val: u16 = 0;
                let mut mux_val: u16 = 0;
                for i in 0..16 {
                    if sim.pin(NET_ROM_D[i]).as_bool() { rom_val |= 1 << i; }
                    if sim.pin(NET_RAM_D[i]).as_bool() { ram_val |= 1 << i; }
                    if sim.pin(NET_MUX_Y[i]).as_bool() { mux_val |= 1 << i; }
                }
                
                let sel = sim.pin(NET_MUX_SELECT).as_bool();
                let init_pin = sim.pin(NET_INIT).as_bool();
                let vout_pin = sim.pin(NET_V_OUT).as_bool();

                info!(
                    "Sequenzer Phase: CQ0 | Addr: {=u8} | SEL: {=bool} (Init: {=bool}, V_Out: {=bool}) | ROM: 0x{=u16:04X} | RAM: 0x{=u16:04X} | MUX: 0x{=u16:04X} (Max Queue: {=usize})",
                    addr, sel, init_pin, vout_pin, rom_val, ram_val, mux_val, sim.max_queue_depth
                );
            } else {
                info!("Sequenzer Phase: CQ{=u8} (Max Queue: {=usize} Events)", current_state, sim.max_queue_depth);
            }
            last_state = current_state;
        }

        outputs.set_led(q0);
        
        outputs.d0.set_level(if sim.pin(NET_MUX_Y[0]).as_bool() { Level::High } else { Level::Low });
        outputs.d1.set_level(if sim.pin(NET_MUX_Y[1]).as_bool() { Level::High } else { Level::Low });
        outputs.d2.set_level(if sim.pin(NET_MUX_Y[2]).as_bool() { Level::High } else { Level::Low });
        outputs.d3.set_level(if sim.pin(NET_MUX_Y[3]).as_bool() { Level::High } else { Level::Low });
        outputs.d4.set_level(if sim.pin(NET_MUX_Y[4]).as_bool() { Level::High } else { Level::Low });
        outputs.d5.set_level(if sim.pin(NET_MUX_Y[5]).as_bool() { Level::High } else { Level::Low });
        outputs.d6.set_level(if sim.pin(NET_MUX_Y[6]).as_bool() { Level::High } else { Level::Low });
        outputs.d7.set_level(if sim.pin(NET_MUX_Y[7]).as_bool() { Level::High } else { Level::Low });
        outputs.a0.set_level(if sim.pin(NET_MUX_Y[8]).as_bool() { Level::High } else { Level::Low });
        outputs.wr.set_level(if sim.pin(NET_PCF_WR_N).as_bool() { Level::High } else { Level::Low });
        outputs.reset.set_level(if sim.pin(NET_PCF_RESET_N).as_bool() { Level::High } else { Level::Low });
        outputs.clk.set_level(if sim.pin(NET_CLK).as_bool() { Level::High } else { Level::Low });

        Timer::after_millis(5).await;
    }
}

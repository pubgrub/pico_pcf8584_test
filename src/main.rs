#![no_std]
#![no_main]

use defmt::{error, info};
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_time::{Instant, Timer};
use panic_probe as _;

mod timing;
#[allow(unused_imports)]
use timing::*;

mod types;
use types::*;

mod gates;
mod chips;

mod simulator;
use simulator::*;

mod circuits;
use circuits::*;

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

    if build_demo_circuit(&mut sim).is_err() {
        error!("Aufbau der Demo-Schaltung fehlgeschlagen");
        panic!("build_demo_circuit failed");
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
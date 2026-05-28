#![no_std]
#![no_main]

use defmt::{error, info};
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_time::{Instant, Timer};
use panic_probe as _;

mod timing;
#[allow(unused_imports)]
use timing::*;

mod types;
use types::*;

mod gates;
mod chips;
mod chip;

mod simulator;
use simulator::*;

mod circuits;
use circuits::*;

mod board;
use board::*;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    info!("Starte Logik-Simulator auf dem Pico");

    let mut board = BoardIo::new(p.PIN_26, p.PIN_27, p.PIN_25);
    
    let mut sim = Simulator::new();

    if build_demo_circuit(&mut sim).is_err() {
        error!("Aufbau der Demo-Schaltung fehlgeschlagen");
        panic!("build_demo_circuit failed");
    }

    let start_time = Instant::now();
    let mut last_hw_a = false;
    let mut last_hw_b = false;

    let mut last_state = 0;

    loop {
        let elapsed_ms: u64 = start_time.elapsed().as_millis() as u64;
        let target_sim_ns = elapsed_ms / REAL_MS_PER_SIM_NS;

        // active-low Taster: gedrückt => true
        let current_hw_a = board.read_button_a();
        let current_hw_b = board.read_button_b();
        
        // Button A: rising edge erzeugt einen kurzen Clock-Puls
        if current_hw_a && !last_hw_a {
            //info!("Clock-Taster gedrückt");

            if sim.schedule_abs(target_sim_ns, PIN_CLK, LogicLevel::High).is_err() {
                error!("Clock-High Event fehlgeschlagen");
                panic!("schedule_abs CLK high failed");
            }

            if sim.schedule_abs(target_sim_ns + 1, PIN_CLK, LogicLevel::Low).is_err() {
                error!("Clock-Low Event fehlgeschlagen");
                panic!("schedule_abs CLK low failed");
            }
        }
        last_hw_a = current_hw_a;

        // Button B: Reset direkt auf MR
        if current_hw_b != last_hw_b {
            info!("Reset geändert: {}", current_hw_b);

            if sim
                .schedule_abs(target_sim_ns, PIN_RESET, LogicLevel::from_bool(current_hw_b))
                .is_err()
            {
                error!("Reset-Event fehlgeschlagen");
                panic!("schedule_abs RESET failed");
            }
        }
        last_hw_b = current_hw_b;

        if sim.run_until(target_sim_ns).is_err() {
            error!("Simulation fehlgeschlagen");
            panic!("run_until failed");
        }

        
        if let Some(state) = active_4017_state(&sim) {
            if state != last_state {
                info!("4017 Zustand: Q{}", state);
                last_state = state;
            }
        } else {
            info!("4017 Zustand: kein aktiver Ausgang");
            
        }

        board.set_led(sim.pin(PIN_Q0).as_bool());
        
        Timer::after_millis(10).await;

    }
}
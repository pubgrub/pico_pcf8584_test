#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_rp::init;
use embassy_rp::peripherals::{PIN_6, PIN_7, PIN_8, PIN_9, PIN_10, PIN_11, PIN_12, PIN_13, PIN_18, PIN_19, PIN_20, PIN_21};
use embassy_rp::Peri;
use embassy_time::{Duration, Instant, Timer};
use defmt_rtt as _;
use panic_probe as _;

const RAM_SIZE: usize = 256;
const ROM_SIZE: usize = 256;

// Each word is 16 bits: [data(8), a0(1), pin_needed(1), reserved(5), eor(1)]
// Parameter: data - 8 bits of data to write
// Parameter: a0 - whether to set A0 high or low
// Parameter: pin_needed - whether the logic requires pin5 to be low to proceed
// Parameter: eor - whether this is the end of the sequence (resets the state machine)

const ROM_SEQUENCE: [u16; 5] = [
    // Example sequence to initialize the PCF chip
    encode_word(0x80, true, false, false),
    encode_word(0x14, false, false, false),
    encode_word(0xA0, true, false, false),
    encode_word(0xA0, false, false, false),
    encode_word(0xC1, true, false, true)
];

const RAM_SEQUENCE: [u16; 8] = [
    encode_word(0xA0, false, false, false),
    encode_word(0xB1, true, true, false),
    encode_word(0xC2, true, true, false),
    encode_word(0xD3, true, true, false),
    encode_word(0xE4, true, true, false),
    encode_word(0xF5, true, true, false),
    encode_word(0x01, true, true, false),
    encode_word(0x00, false, false, true),
];

const fn encode_word(data: u8, a0: bool, pin_needed: bool, eor: bool) -> u16 {
    (data as u16)
        | ((a0 as u16) << 8)
        | ((pin_needed as u16) << 9)
        | ((eor as u16) << 15)
}

struct Rom {
    data: [u16; ROM_SIZE],
}

impl Rom {
    fn new() -> Self {
        let mut data = [0u16; ROM_SIZE];
        data[..ROM_SEQUENCE.len()].copy_from_slice(&ROM_SEQUENCE);
        Self { data }
    }

    fn read(&self, addr: u8) -> u16 {
        self.data[addr as usize]
    }
}

struct Ram {
    data: [u16; RAM_SIZE],
}

impl Ram {
    fn new() -> Self {
        let mut data = [0u16; RAM_SIZE];
        data[..RAM_SEQUENCE.len()].copy_from_slice(&RAM_SEQUENCE);
        Self { data }
    }

    fn read(&self, addr: u8) -> u16 {
        self.data[addr as usize]
    }
}

const CLOCK_HALF_PERIOD: Duration = Duration::from_micros(100);

struct PcfBus {
    d0: Output<'static>,
    d1: Output<'static>,
    d2: Output<'static>,
    d3: Output<'static>,
    d4: Output<'static>,
    d5: Output<'static>,
    d6: Output<'static>,
    d7: Output<'static>,
    a0: Output<'static>,
    wr_cs: Output<'static>,
    reset: Output<'static>,
    clk: Output<'static>,
}

impl PcfBus {
    fn new(
        d0_pin: Peri<'static, PIN_20>,
        d1_pin: Peri<'static, PIN_19>,
        d2_pin: Peri<'static, PIN_18>,
        d3_pin: Peri<'static, PIN_13>,
        d4_pin: Peri<'static, PIN_12>,
        d5_pin: Peri<'static, PIN_11>,
        d6_pin: Peri<'static, PIN_10>,
        d7_pin: Peri<'static, PIN_9>,
        a0_pin: Peri<'static, PIN_21>,
        wr_cs_pin: Peri<'static, PIN_8>,
        reset_pin: Peri<'static, PIN_7>,
        clk_pin: Peri<'static, PIN_6>,
    ) -> Self {
        Self {
            d0: Output::new(d0_pin, Level::Low),
            d1: Output::new(d1_pin, Level::Low),
            d2: Output::new(d2_pin, Level::Low),
            d3: Output::new(d3_pin, Level::Low),
            d4: Output::new(d4_pin, Level::Low),
            d5: Output::new(d5_pin, Level::Low),
            d6: Output::new(d6_pin, Level::Low),
            d7: Output::new(d7_pin, Level::Low),
            a0: Output::new(a0_pin, Level::Low),
            wr_cs: Output::new(wr_cs_pin, Level::High),
            reset: Output::new(reset_pin, Level::High),
            clk: Output::new(clk_pin, Level::Low),
        }
    }

    fn set_data(&mut self, data: u8) {
        self.d0.set_level(if data & 0x01 != 0 { Level::High } else { Level::Low });
        self.d1.set_level(if data & 0x02 != 0 { Level::High } else { Level::Low });
        self.d2.set_level(if data & 0x04 != 0 { Level::High } else { Level::Low });
        self.d3.set_level(if data & 0x08 != 0 { Level::High } else { Level::Low });
        self.d4.set_level(if data & 0x10 != 0 { Level::High } else { Level::Low });
        self.d5.set_level(if data & 0x20 != 0 { Level::High } else { Level::Low });
        self.d6.set_level(if data & 0x40 != 0 { Level::High } else { Level::Low });
        self.d7.set_level(if data & 0x80 != 0 { Level::High } else { Level::Low });
    }

    fn set_a0(&mut self, value: bool) {
        self.a0.set_level(if value { Level::High } else { Level::Low });
    }

    async fn write_word(&mut self, word: u16) {
        let data = (word & 0xFF) as u8;
        let a0 = (word & (1 << 8)) != 0;
        self.set_data(data);
        self.set_a0(a0);
        self.wr_cs.set_low();
        Timer::after(Duration::from_micros(5)).await;
        self.wr_cs.set_high();
    }

    async fn reset_pcf(&mut self) {
        self.reset.set_low();
        Timer::after(Duration::from_micros(10)).await;
        self.reset.set_high();
    }

    async fn set_clock(&mut self, level: bool) {
        self.clk.set_level(if level { Level::High } else { Level::Low });
    }

}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    defmt::info!("booted");
    let p = init(Default::default());

    let led = Output::new(p.PIN_25, Level::Low);
    let bus = PcfBus::new(
        p.PIN_20,
        p.PIN_19,
        p.PIN_18,
        p.PIN_13,
        p.PIN_12,
        p.PIN_11,
        p.PIN_10,
        p.PIN_9,
        p.PIN_21,
        p.PIN_8,
        p.PIN_7,
        p.PIN_6,
    );

    let pin5 = Input::new(p.PIN_16, Pull::Up);
    let init_pin = Input::new(p.PIN_27, Pull::Down);
    let video_out_pin = Input::new(p.PIN_26, Pull::Down);
    
    let led_token = led_task(led).unwrap();
    _spawner.spawn(led_token);


    logic_task(bus, pin5, init_pin, video_out_pin).await;
}

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) {
    let mut state = false;
    loop {
        state = !state;
        led.set_level(if state { Level::High } else { Level::Low });
        Timer::after(Duration::from_millis(500)).await;
    }
}


async fn logic_task(
    mut bus: PcfBus,
    pin5: Input<'static>,
    init_pin: Input<'static>,
    video_out_pin: Input<'static>,
) {
    let rom = Rom::new();
    let ram = Ram::new();

    let mut ff_q = false;
    let mut prev_or = false;
    let mut prev_and = false;
    let mut prev_clock = false;
    let mut prev_init = false;
    let mut address: u8 = 0;

    let mut clock = false;
    let mut next_tick = Instant::now() + CLOCK_HALF_PERIOD;
    defmt::info!("Starting main logic task");

    loop {

        Timer::at(next_tick).await;
        next_tick += CLOCK_HALF_PERIOD;

        clock = !clock;
        bus.set_clock(clock).await;
        let falling_edge = !clock && prev_clock;
        prev_clock = clock;

        let init_active = init_pin.is_high() && !falling_edge;
        if !prev_init && init_active {
            defmt::info!("Initialization triggered");
            prev_init = true;
        } else if prev_init && !init_active {
            defmt::info!("Initialization released");
            prev_init = false;
        }

        let video_out_active = video_out_pin.is_high() && !falling_edge;
        let or_input = init_active || video_out_active;
        if !prev_or && or_input {
            ff_q = true;
            defmt::info!("FF Q ON");
        }
        prev_or = or_input;


        let pin5_ready = pin5.is_low();
        let use_rom = init_active;
        let current_word = if use_rom {
            rom.read(address)
        } else {
            ram.read(address)
        };

        let pin_needed = (current_word & (1 << 9)) != 0;
        let pin_ok = !pin_needed || pin5_ready;
        let and_output = ff_q && clock && pin_ok;

        if !prev_and && and_output {
            address = address.wrapping_add(1);
        }
        prev_and = and_output;

        if falling_edge && ff_q {
            defmt::info!("Writing word to PCF8584: {}", current_word    );
            bus.write_word(current_word).await;
        }

        if (current_word & (1 << 15)) != 0 {
            bus.reset_pcf().await;
            ff_q = false;
            address = 0;
        }
    }
}

#![allow(dead_code)]

use embassy_rp::{
    Peri,
    gpio::{Input, Level, Output, Pull},
    peripherals,
};

pub struct BoardIo<'d> {
    button_a: Input<'d>,
    button_b: Input<'d>,
    led: Output<'d>,
}

impl<'d> BoardIo<'d> {
    pub fn new(
        pin_26: Peri<'d, peripherals::PIN_26>,
        pin_27: Peri<'d, peripherals::PIN_27>,
        pin_25: Peri<'d, peripherals::PIN_25>,
    ) -> Self {
        Self {
            button_a: Input::new(pin_26, Pull::Down),
            button_b: Input::new(pin_27, Pull::Down),
            led: Output::new(pin_25, Level::Low),
        }
    }

    #[inline]
    pub fn read_button_a(&self) -> bool {
        self.button_a.is_high()
    }

    #[inline]
    pub fn read_button_b(&self) -> bool {
        self.button_b.is_high()
    }

    #[inline]
    pub fn set_led(&mut self, on: bool) {
        if on {
            self.led.set_high();
        } else {
            self.led.set_low();
        }
    }
}
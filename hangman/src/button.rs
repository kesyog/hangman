// Copyright 2023 Google LLC
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     https://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use crate::pac::{
    self,
    gpio::{Gpio, vals::Sense},
};
use embassy_nrf::Peri;
use embassy_nrf::gpio::{Input, Pin, Port, Pull};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Polarity {
    ActiveLow,
    ActiveHigh,
}

pub struct Button {
    input: Input<'static>,
    polarity: Polarity,
    port: Port,
    pin_number: u8,
}

impl Button {
    pub fn new(pin: Peri<'static, impl Pin>, polarity: Polarity, pull: bool) -> Self {
        let port = pin.port();
        let pin_number = pin.pin();
        let input = match polarity {
            Polarity::ActiveLow => {
                let pull = if pull { Pull::Up } else { Pull::None };
                Input::new(pin, pull)
            }
            Polarity::ActiveHigh => {
                let pull = if pull { Pull::Down } else { Pull::None };
                Input::new(pin, pull)
            }
        };
        Self {
            input,
            polarity,
            port,
            pin_number,
        }
    }

    pub async fn wait_for_press(&mut self) {
        match self.polarity {
            Polarity::ActiveLow => self.input.wait_for_falling_edge().await,
            Polarity::ActiveHigh => self.input.wait_for_rising_edge().await,
        }
    }

    fn port_regs(&self) -> Gpio {
        match self.port {
            Port::Port0 => pac::P0,
            #[cfg(feature = "nrf52840")]
            Port::Port1 => pac::P1,
        }
    }

    /// Enable pin sensing mechanism (SENSE) for button's pin. Useful for allowing button to wake
    /// MCU from sleep modes.
    ///
    /// # Safety
    ///
    /// This breaks invariants in the embassy hal's GPIO driver. One should disable the sense line
    /// before using the embassy hal's GPIO driver, including pin re-initialization after wakeup.
    pub unsafe fn enable_sense(&mut self) {
        let sense = match self.polarity {
            Polarity::ActiveLow => Sense::Low,
            Polarity::ActiveHigh => Sense::High,
        };
        self.port_regs()
            .pin_cnf(usize::from(self.pin_number))
            .modify(|w| w.set_sense(sense));
    }
}

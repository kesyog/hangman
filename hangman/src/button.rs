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

//! Button driver with support for waking the MCU from system OFF

use crate::pac::{
    self,
    p0::{RegisterBlock, PIN_CNF},
};
use embassy_nrf::gpio::{AnyPin, Input, Pin, Port, Pull};

/// Logic level of a button when it is pressed
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Polarity {
    /// Pin is low when pressed
    ActiveLow,
    /// Pin is high when pressed
    ActiveHigh,
}

/// Push button connected to a GPIO pin
pub struct Button {
    input: Input<'static, AnyPin>,
    polarity: Polarity,
    port: Port,
    pin_number: u8,
}

impl Button {
    /// Configure `pin` as a button input
    ///
    /// If `pull` is true, enable the internal pull resistor that holds the pin at its unpressed level.
    pub fn new(pin: AnyPin, polarity: Polarity, pull: bool) -> Self {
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

    /// Wait for the button to transition from unpressed to pressed
    pub async fn wait_for_press(&mut self) {
        match self.polarity {
            Polarity::ActiveLow => self.input.wait_for_falling_edge().await,
            Polarity::ActiveHigh => self.input.wait_for_rising_edge().await,
        }
    }

    unsafe fn steal_port(&self) -> &'static RegisterBlock {
        match self.port {
            Port::Port0 => unsafe { &(*pac::P0::ptr()) },
            #[cfg(feature = "nrf52840")]
            Port::Port1 => unsafe { &(*pac::P1::ptr()) },
        }
    }

    unsafe fn steal_pin_cnf(&self) -> &'static PIN_CNF {
        let port = unsafe { self.steal_port() };
        &port.pin_cnf[usize::from(self.pin_number)]
    }

    /// Enable pin sensing mechanism (SENSE) for button's pin. Useful for allowing button to wake
    /// MCU from sleep modes.
    ///
    /// # Safety
    ///
    /// This breaks invariants in the embassy hal's GPIO driver. One should disable the sense line
    /// before using the embassy hal's GPIO driver, including pin re-initialization after wakeup.
    pub unsafe fn enable_sense(&mut self) {
        let cfg = unsafe { self.steal_pin_cnf() };
        match self.polarity {
            Polarity::ActiveLow => cfg.modify(|_, w| w.sense().low()),
            Polarity::ActiveHigh => cfg.modify(|_, w| w.sense().high()),
        }
    }
}

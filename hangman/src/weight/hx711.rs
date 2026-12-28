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

//! Hx711 driver using embassy_nrf-friendly types

use super::{Sample, SampleProducerMut};
use crate::{blocking_hal::prelude::_embedded_hal_blocking_delay_DelayUs, SharedDelay};
use embassy_nrf::gpio::{AnyPin, Input, Output};
use embassy_time::{Duration, Instant, Timer};

enum PowerState {
    Off,
    On,
}

/// Avia Semiconductor HX711 24-bit ADC
pub struct Hx711<'d> {
    data: Input<'d, AnyPin>,
    clock: Output<'d, AnyPin>,
    state: PowerState,
    delay: &'static SharedDelay,
}

impl<'d> Hx711<'d> {
    /// Create a new driver. The ADC is left powered down until the first sample.
    pub fn new(
        data: Input<'d, AnyPin>,
        mut clock: Output<'d, AnyPin>,
        delay: &'static SharedDelay,
    ) -> Self {
        clock.set_high();
        Self {
            data,
            clock,
            state: PowerState::Off,
            delay,
        }
    }

    /// Returns true if the ADC is powered up
    pub fn is_powered(&self) -> bool {
        matches!(self.state, PowerState::On)
    }

    /// Put the ADC into power-down mode
    pub async fn power_down(&mut self) {
        self.clock.set_high();
        // HX711 requires PD_SCK high >= 60 us to enter Power-Down mode.
        Timer::after(Duration::from_micros(65)).await;
        self.state = PowerState::Off;
    }

    /// Wake the ADC and wait for its output to settle
    pub async fn power_up(&mut self) {
        self.clock.set_low();
        // Typical output settling time is 400ms at 10Hz or 50ms at 80Hz sample rate
        Timer::after(Duration::from_millis(50)).await;
        self.state = PowerState::On;
    }

    /// Wait for the next measurement to be ready and read it out
    ///
    /// Returns `None` if the ADC is powered down.
    pub async fn take_measurement(&mut self) -> Option<Sample<i32>> {
        if let PowerState::Off = self.state {
            return None;
        }

        let mut n_skips: usize = 0;

        loop {
            self.data.wait_for_low().await;
            let timestamp = Instant::now();
            let mut delay = self.delay.lock().await;
            let read_start = Instant::now();

            // Use a critical section to minimize the chance of interrupts causing unexpected delays.
            // Keep PD_SCK high brief (~350 ns) so SoftDevice preemption is unlikely to hold PD_SCK
            // high >= 60 us (which powers down the HX711). Derive cycle count from HFCLK_FREQ (fixed
            // at 64 MHz on nRF52) because embedded-hal's delay_us has 1 us minimum resolution.
            const CLOCK_HIGH_NS: u32 = 350;
            const HIGH_CYCLES: u32 =
                (crate::blocking_hal::clocks::HFCLK_FREQ / 1_000_000) * CLOCK_HIGH_NS / 1_000;
            let raw_reading = critical_section::with(|_| {
                let mut reading = 0;
                for i in (0..24).rev() {
                    self.clock.set_high();
                    // >= 200 ns min high time (T3) and <= 100 ns DOUT settle (T2)
                    cortex_m::asm::delay(HIGH_CYCLES);
                    if self.data.is_high() {
                        reading |= 1 << i;
                    }
                    self.clock.set_low();
                    delay.delay_us(1_u8);
                }

                // Additional pulses
                // 1 => (CH1) gain = 128
                // 2 => (CH2) gain = 32 (not connected)
                // 3 => (CH1) gain = 64
                let n_pulses = 1;
                for _ in 0..n_pulses {
                    self.clock.set_high();
                    cortex_m::asm::delay(HIGH_CYCLES);
                    self.clock.set_low();
                    delay.delay_us(1_u8);
                }
                reading
            });
            drop(delay);

            if read_start.elapsed() >= Duration::from_micros(100) {
                defmt::warn!("HX711 read preempted; discarding sample and resetting");
                self.power_down().await;
                self.power_up().await;
                continue;
            }

            // The HX711 gives a 24-bit signed reading, which is initially stored in a u32 container.
            // Unsigned for sane shifting and 32-bit because there is no u24 Rust primitive. Convert it
            // to a signed integer so that it is interpreted correctly.
            let value = hangman_utils::convert_signed_to_i32::<24>(raw_reading);
            // HX711 sometimes spontaneously returns -1 (0xFFFFFF)
            if value == -1 && n_skips < 3 {
                n_skips += 1;
                defmt::warn!("Skipping -1 reading");
            } else {
                defmt::trace!("Raw = 0x{=u32:X}", raw_reading);
                return Some(Sample { timestamp, value });
            }
        }
    }
}

impl<'d> SampleProducerMut for Hx711<'d> {
    type Output = i32;

    async fn sample(&mut self) -> Sample<<Hx711<'d> as SampleProducerMut>::Output> {
        if !self.is_powered() {
            self.power_up().await;
        }
        self.take_measurement().await.unwrap()
    }
}

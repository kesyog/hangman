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

use crate::pac::{self, gpio::vals::Sense};

/// Disable pin sensing mechanism (SENSE) for all GPIO pins, matching the default on-reset state.
///
/// # Safety
///
/// This may break invariants in the embassy hal's GPIO driver. Recommended to only use this before
/// system off or at wakeup before performing any GPIO initialization.
pub unsafe fn disable_all_gpio_sense() {
    #[cfg(feature = "nrf52840")]
    for idx in 0..16 {
        // Port 1 on nRF52840 only implements 16 pins (P1.00..P1.15).
        pac::P1
            .pin_cnf(idx)
            .modify(|w| w.set_sense(Sense::Disabled));
    }
    for idx in 0..32 {
        pac::P0
            .pin_cnf(idx)
            .modify(|w| w.set_sense(Sense::Disabled));
    }
}

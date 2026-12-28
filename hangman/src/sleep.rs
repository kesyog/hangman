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

//! System OFF (deep sleep) entry

extern crate alloc;
use core::ops::DerefMut;

use crate::{button::Button, pac, util};
use alloc::boxed::Box;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::Mutex};
use once_cell::sync::OnceCell;

/// Function to be run right before entering system OFF
pub type SystemOffCb = Box<dyn FnOnce() + Send + Sync>;

static SYSTEM_OFF_CB: OnceCell<Mutex<CriticalSectionRawMutex, Option<SystemOffCb>>> =
    OnceCell::new();

/// Register a callback to be run right before entering system OFF e.g. to power down peripherals
///
/// Only one callback can be registered. Subsequent calls log an error and are otherwise ignored.
pub fn register_system_off_callback(callback: SystemOffCb) {
    if SYSTEM_OFF_CB.set(Mutex::new(Some(callback))).is_err() {
        defmt::error!("SYSTEM OFF callback already registered");
    }
}

/// Set system into system OFF mode with the given button as the wakeup trigger.
///
/// Upon wakeup, the MCU will reset with no RAM retained. Some system registers may retain their
/// previous values (see nRF52 manual). The wakeup button's GPIO latch line should be reset at boot
/// to be able to work with the `embassy_nrf` HAL's GPIO event functionality.
///
/// # Safety
///
/// Should not be called with any pending GPIO events
pub async unsafe fn system_off(mut wakeup_button: Button) -> ! {
    if let Some(callback) = SYSTEM_OFF_CB.get() {
        if let Some(callback) = callback.lock().await.deref_mut().take() {
            defmt::debug!("Calling registered system OFF callback");
            callback();
        } else {
            // It's a programmer error for SYSTEM_OFF_CB to be Some but the callback to be None
            defmt::error!("Registered system OFF callback empty");
        }
    }

    defmt::info!("Going to system OFF");

    // Configure wakeup SENSE and clear LATCH after running async callbacks/logging, with the
    // GPIOTE PORT interrupt disabled so embassy's ISR cannot clear SENSE before System OFF.
    // SAFETY:
    // * We have exclusive control of the button
    // * There are no pending GPIO events
    critical_section::with(|_| unsafe {
        let gpiote = &(*pac::GPIOTE::ptr());
        gpiote.intenclr.write(|w| w.port().clear());
        gpiote.events_port.reset();

        util::disable_all_gpio_sense();
        wakeup_button.enable_sense();
        (*pac::P0::ptr()).latch.write(|w| w.bits(0xFFFFFFFF));
        #[cfg(feature = "nrf52840")]
        (*pac::P1::ptr()).latch.write(|w| w.bits(0xFFFF));
    });

    let err = unsafe { nrf_softdevice::raw::sd_power_system_off() };
    if err == nrf_softdevice::raw::NRF_ERROR_SOC_POWER_OFF_SHOULD_NOT_RETURN {
        defmt::info!("Good night, moon");
    } else {
        defmt::error!("sd_power_system_off returned error: {=u32}", err);
    }

    // We need an infinite loop here for emulated system OFF mode (with a debugger attached)
    #[allow(clippy::empty_loop)]
    loop {}
}

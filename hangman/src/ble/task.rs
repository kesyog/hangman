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

use super::{advertising, MeasureChannel};
use crate::button::Button;
use crate::{battery_voltage, weight};
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::Duration;
use nrf_softdevice::ble::{peripheral::AdvertiseError, Connection};
use nrf_softdevice::Softdevice;

async fn system_off(
    measure_ch: MeasureChannel,
    sync: &'static Signal<NoopRawMutex, ()>,
    wakeup_button: Button,
) -> ! {
    // Ensure any active sampling, calibration, or NVM flash flush finishes and the ADC is
    // powered down before entering System OFF.
    sync.reset();
    let stop_fut = async {
        measure_ch.send(weight::Command::StopSampling).await;
        measure_ch.send(weight::Command::Sync(sync)).await;
        sync.wait().await;
    };
    if embassy_time::with_timeout(Duration::from_secs(5), stop_fut)
        .await
        .is_err()
    {
        defmt::error!("Timed out waiting for weight task to stop before system OFF");
    }
    // We won't return from this
    // SAFETY: there are no pending GPIO events
    unsafe { crate::sleep::system_off(wakeup_button).await }
}

/// Advertise, serve a single connection, and then enter system OFF
///
/// System OFF is also entered if advertising times out or if the battery is critically low. The
/// device restarts from reset once the wakeup button is pressed.
#[embassy_executor::task]
pub async fn task(sd: &'static Softdevice, measure_ch: MeasureChannel, wakeup_button: Button) {
    defmt::debug!("Starting BLE task");
    let sync = crate::make_static!(Signal<NoopRawMutex, ()>, Signal::new());
    // Check for low battery voltage at startup
    if battery_voltage::is_critically_low() {
        defmt::error!("🔋💀 Battery voltage critically low!");
        system_off(measure_ch, sync, wakeup_button).await;
    }

    const ADVERTISED_NAME_STR: Result<&str, core::str::Utf8Error> =
        core::str::from_utf8(super::ADVERTISED_NAME);
    defmt::info!("Advertising as {=str}", ADVERTISED_NAME_STR.unwrap());
    let conn: Connection = match advertising::start(sd).await {
        Ok(conn) => conn,
        Err(AdvertiseError::Timeout) => {
            defmt::warn!("Advertising timeout");
            system_off(measure_ch, sync, wakeup_button).await
        }
        Err(AdvertiseError::NoFreeConn) => {
            defmt::error!("No free connection");
            system_off(measure_ch, sync, wakeup_button).await
        }
        Err(AdvertiseError::Raw(err)) => {
            defmt::error!("Advertising error: {=u32}", err as u32);
            system_off(measure_ch, sync, wakeup_button).await
        }
    };
    defmt::info!("Peer connected");
    super::gatt_server::run(&conn, &measure_ch).await;
    defmt::info!("Disconnected");
    system_off(measure_ch, sync, wakeup_button).await;
}

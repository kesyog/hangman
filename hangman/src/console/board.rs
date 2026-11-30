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

use super::{Driver, UsbDriver};
use crate::make_static;
use embassy_nrf::Peri;
use embassy_nrf::interrupt::{InterruptExt, Priority, typelevel::Binding};
use embassy_nrf::peripherals::USBD;
use embassy_nrf::usb::InterruptHandler;
use embassy_nrf::usb::vbus_detect::SoftwareVbusDetect;
use embassy_usb::UsbDevice;
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};

pub fn setup_usb(
    usbd: Peri<'static, USBD>,
    irqs: impl Binding<embassy_nrf::interrupt::typelevel::USBD, InterruptHandler<USBD>> + 'static,
    usb_detect_ref: &'static SoftwareVbusDetect,
) -> (
    UsbDevice<'static, UsbDriver>,
    CdcAcmClass<'static, UsbDriver>,
) {
    // Interrupt priority levels 0, 1, and 4 are reserved for the SoftDevice
    embassy_nrf::interrupt::USBD.set_priority(Priority::P5);

    // Create the driver, from the HAL.
    let driver = Driver::new(usbd, irqs, usb_detect_ref);

    // Create embassy-usb Config (composite IAD defaults 0xEF/0x02/0x01 work out of the box on Windows)
    let mut config = embassy_usb::Config::new(0xc0de, 0xcafe);
    config.manufacturer = Some("Kes LLC");
    config.product = Some("KesOMatic");
    config.serial_number = Some("deadbeef");
    config.max_power = 100;
    config.max_packet_size_0 = 64;

    struct Resources {
        config_descriptor: [u8; 256],
        bos_descriptor: [u8; 256],
        msos_descriptor: [u8; 256],
        control_buf: [u8; 64],
        serial_state: State<'static>,
    }
    let res: &mut Resources = make_static!(
        Resources,
        Resources {
            config_descriptor: [0; 256],
            bos_descriptor: [0; 256],
            msos_descriptor: [0; 256],
            control_buf: [0; 64],
            serial_state: State::new(),
        }
    );

    // Create embassy-usb DeviceBuilder using the driver and config.
    let mut builder = embassy_usb::Builder::new(
        driver,
        config,
        &mut res.config_descriptor,
        &mut res.bos_descriptor,
        &mut res.msos_descriptor,
        &mut res.control_buf,
    );

    // Create classes on the builder.
    let class = CdcAcmClass::new(&mut builder, &mut res.serial_state, 64);

    (builder.build(), class)
}

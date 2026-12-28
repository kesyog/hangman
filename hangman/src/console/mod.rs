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

//! USB serial console
//!
//! Currently just echoes back anything that it receives.

pub mod board;
pub mod task;

use embassy_nrf::{
    peripherals,
    usb::{vbus_detect::SoftwareVbusDetect, Driver},
};

/// USB driver that relies on the SoftDevice for VBUS detection events
pub type UsbDriver = Driver<'static, peripherals::USBD, &'static SoftwareVbusDetect>;

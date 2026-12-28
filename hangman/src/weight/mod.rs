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

//! Weight measurement
//!
//! Readings pass through a chain of `SampleProducerMut`s: the raw ADC reading is median filtered,
//! converted to kg using the stored calibration, and finally tared. [`Command`]s sent to
//! [`task_function`] control sampling and select which stage of the chain to read from.

pub mod ads1230;
pub mod average;
mod calibrate;
pub mod hx711;
pub mod median;
mod tare;
mod task;

extern crate alloc;

use crate::nonvolatile::Nvm;
pub use ads1230::Ads1230;
use alloc::boxed::Box;
use core::ops::DerefMut;
use embassy_sync::blocking_mutex::raw::{NoopRawMutex, RawMutex};
use embassy_sync::mutex::Mutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant};
pub use hx711::Hx711;
use once_cell::sync::OnceCell;
pub use task::task_function;

static SAMPLING_INTERVAL_HZ: OnceCell<usize> = OnceCell::new();
// Temporary defaults for test load cell
// TODO: provide better defaults for Hangman P1_0
/// Calibration slope, in kg per ADC count, to use if there is no stored calibration
pub const DEFAULT_CALIBRATION_M: f32 = 4.675_038e-6;
/// Calibration offset, in ADC counts, to use if there is no stored calibration
pub const DEFAULT_CALIBRATION_B: i32 = -100598;

type RawReading = i32;
/// Called with the time since the start of sampling and the reading in ADC counts
pub type OnRawMeasurementCb = dyn FnMut(Duration, RawReading);
/// Called with the time since the start of sampling and the weight in kg
pub type OnCalibratedMeasurementCb = dyn FnMut(Duration, f32);
/// Called with the time since the start of sampling and the tared weight in kg
pub type OnTaredMeasurementCb = dyn FnMut(Duration, f32);

/// Processing to apply to samples, along with an optional callback to run on each one
pub enum SampleType {
    /// Straight from the ADC
    Raw(Option<Box<OnRawMeasurementCb>>),
    /// Median filtered
    FilteredRaw(Option<Box<OnRawMeasurementCb>>),
    /// Median filtered and converted to kg
    Calibrated(Option<Box<OnCalibratedMeasurementCb>>),
    /// Median filtered, converted to kg, and tared
    Tared(Option<Box<OnTaredMeasurementCb>>),
}

/// Commands accepted by [`task_function`]
pub enum Command {
    /// Start measuring continuously
    StartSampling(SampleType),
    /// Stop measuring and power down the ADC
    StopSampling,
    /// Use the current weight as the new zero. Ignored while measuring.
    Tare,
    /// Record the current reading as a calibration point for the given known weight in kg. Ignored
    /// while measuring.
    AddCalibrationPoint(f32),
    /// Calculate new calibration constants from the recorded points and store them in Flash
    SaveCalibration,
    /// Signals once all previously queued commands have finished executing.
    Sync(&'static Signal<NoopRawMutex, ()>),
}

impl defmt::Format for Command {
    fn format(&self, fmt: defmt::Formatter) {
        match self {
            Command::StartSampling(SampleType::Raw(_)) => defmt::write!(fmt, "StartSampling (Raw)"),
            Command::StartSampling(SampleType::FilteredRaw(_)) => {
                defmt::write!(fmt, "StartSampling (FilteredRaw)");
            }
            Command::StartSampling(SampleType::Calibrated(_)) => {
                defmt::write!(fmt, "StartSampling (Calibrated)");
            }
            Command::StartSampling(SampleType::Tared(_)) => {
                defmt::write!(fmt, "StartSampling (Tared)");
            }
            Command::StopSampling => defmt::write!(fmt, "StopSampling"),
            Command::Tare => defmt::write!(fmt, "Tare"),
            Command::AddCalibrationPoint(known_weight) => {
                defmt::write!(fmt, "AddCalibrationPoint: {=f32}", known_weight);
            }
            Command::SaveCalibration => defmt::write!(fmt, "SaveCalibration"),
            Command::Sync(_) => defmt::write!(fmt, "Sync"),
        }
    }
}

/// Measurement configuration
pub struct Config {
    /// Sample rate that the ADC is configured for in hardware
    pub sampling_interval_hz: usize,
}

/// Set the measurement configuration
///
/// Must be called exactly once, before [`task_function`] is spawned.
pub fn init(config: Config) {
    SAMPLING_INTERVAL_HZ
        .set(config.sampling_interval_hz)
        .expect("weight::init to be called only once");
}

/// Returns the configured sample rate
///
/// Panics if [`init`] has not been called.
pub fn sampling_interval_hz() -> usize {
    *SAMPLING_INTERVAL_HZ
        .get()
        .expect("weight::init to have been called")
}

async fn write_calibration(nvm: &mut Nvm, cal_m: f32, cal_b: RawReading) {
    nvm.write_cal_m(cal_m);
    nvm.write_cal_b(cal_b);
    nvm.flush().await;
}

/// A single measurement
pub struct Sample<T> {
    /// Time at which the ADC signaled that the measurement was ready
    pub timestamp: Instant,
    /// Measured value. Units depend on the producer.
    pub value: T,
}

/// Source of samples that needs exclusive access to take a measurement
pub(crate) trait SampleProducerMut {
    type Output;

    async fn sample(&mut self) -> Sample<Self::Output>;
}

/// Source of samples that can be shared e.g. a [`SampleProducerMut`] wrapped in a [`Mutex`]
pub(crate) trait SampleProducer {
    type Output;

    async fn sample(&self) -> Sample<Self::Output>;
}

impl<T> SampleProducerMut for T
where
    T: SampleProducer,
{
    type Output = T::Output;

    async fn sample(&mut self) -> Sample<Self::Output> {
        SampleProducer::sample(self).await
    }
}

impl<T, M> SampleProducer for Mutex<M, T>
where
    T: SampleProducerMut,
    M: RawMutex,
{
    type Output = T::Output;

    async fn sample(&self) -> Sample<Self::Output> {
        let mut producer = self.lock().await;
        SampleProducerMut::sample(DerefMut::deref_mut(&mut producer)).await
    }
}

impl<T, M> SampleProducer for &Mutex<M, T>
where
    T: SampleProducerMut,
    M: RawMutex,
{
    type Output = T::Output;

    async fn sample(&self) -> Sample<<T as SampleProducerMut>::Output> {
        let mut producer = self.lock().await;
        SampleProducerMut::sample(DerefMut::deref_mut(&mut producer)).await
    }
}

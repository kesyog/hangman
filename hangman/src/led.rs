// Copyright 2026 Google LLC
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

//! Shared status LED state
//!
//! Written by the BLE task and GATT handlers and read by a board's LED task so that it can show the
//! device's state with a distinct blink pattern. Driving the LED itself is left up to each board
//! and gated behind the `led` feature.

use core::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LedState {
    /// Powered on and advertising, no BLE connection yet.
    Idle = 0,
    /// A BLE client is connected but not streaming weight.
    Connected = 1,
    /// Actively streaming weight to a connected client.
    Streaming = 2,
}

static STATE: AtomicU8 = AtomicU8::new(LedState::Idle as u8);

pub fn set(state: LedState) {
    STATE.store(state as u8, Ordering::Relaxed);
}

pub fn get() -> LedState {
    match STATE.load(Ordering::Relaxed) {
        1 => LedState::Connected,
        2 => LedState::Streaming,
        _ => LedState::Idle,
    }
}

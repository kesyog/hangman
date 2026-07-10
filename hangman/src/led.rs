// Shared status-LED state, so a status-LED task can reflect the device's mode with a
// distinct blink pattern. Written from the BLE task / GATT handlers, read by the LED task.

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

// Copyright 2024 Google LLC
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

//! Wrappers around `defmt` logging macros that are no-ops in unit tests

/// Log at the trace level
#[macro_export]
macro_rules! trace {
    ($($arg:tt)*) => {
        if !cfg!(test) {
            defmt::trace!($($arg)*);
        }
    };
}

/// Log at the debug level
#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        if !cfg!(test) {
            defmt::debug!($($arg)*);
        }
    };
}

/// Log at the info level
#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => {
        if !cfg!(test) {
            defmt::info!($($arg)*);
        }
    };
}

/// Log at the warn level
#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => {
        if !cfg!(test) {
            defmt::warn!($($arg)*);
        }
    };
}

/// Log at the error level
#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => {
        if !cfg!(test) {
            defmt::error!($($arg)*);
        }
    };
}

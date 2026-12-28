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

//! Windowed average

use core::ops::{AddAssign, Div, SubAssign};

/// Value that can be averaged by a [`Window`]
pub trait Accumulator {
    /// Wider type used to sum up values without losing precision
    type Sum;
}

impl Accumulator for f32 {
    type Sum = f64;
}

impl Accumulator for i32 {
    type Sum = i64;
}

/// Average over a fixed number of samples
///
/// For window sizes larger than 5, the minimum and maximum samples are discarded.
pub struct Window<T>
where
    T: Accumulator,
{
    window_size: usize,
    accumulator: T::Sum,
    n_samples: usize,
    max: Option<T::Sum>,
    min: Option<T::Sum>,
}

impl<T> Window<T>
where
    T: Accumulator,
{
    /// Create an empty window that averages `window_size` samples
    pub fn new(window_size: usize) -> Self
    where
        T::Sum: Default,
    {
        Self {
            window_size,
            accumulator: Default::default(),
            n_samples: 0,
            max: None,
            min: None,
        }
    }

    /// Add a sample to the window
    ///
    /// Returns the average and resets once the window is full. Otherwise, returns `None`.
    pub fn add_sample(&mut self, sample: T) -> Option<T>
    where
        T::Sum: From<T>
            + SubAssign<T::Sum>
            + AddAssign<T::Sum>
            + Div<Output = T::Sum>
            + num::NumCast
            + Copy
            + Default
            + PartialOrd,
        T: num::NumCast + Copy,
    {
        let sample: T::Sum = sample.into();
        self.accumulator += sample;
        self.n_samples += 1;

        match &mut self.max {
            Some(max) if *max >= sample => (),
            _ => self.max = Some(sample),
        }

        match &mut self.min {
            Some(min) if *min <= sample => (),
            _ => self.min = Some(sample),
        }

        if self.n_samples < self.window_size {
            return None;
        }

        // Remove max and min to reduce the impact of outliers iff window size is above an
        // arbitrary threshold
        if self.window_size > 5 {
            self.accumulator -= self.min.unwrap();
            self.accumulator -= self.max.unwrap();
            self.n_samples -= 2;
        }

        let average = self.accumulator / (<T::Sum as num::NumCast>::from(self.n_samples).unwrap());
        self.reset();
        Some(<T as num::NumCast>::from(average).unwrap())
    }

    /// Discard all samples
    pub fn reset(&mut self)
    where
        T::Sum: Default,
    {
        *self = Self::new(self.window_size);
    }
}

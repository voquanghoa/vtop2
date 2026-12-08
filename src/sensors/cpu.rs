//! CPU Chart Samples: overall CPU usage of the whole machine.

use std::collections::VecDeque;

use sysinfo::System;

/// vtop's `os-utils` measured CPU usage over one second, and vtop started a new
/// measurement every 200 ms. Averaging the last five 200 ms readings gives the
/// same sliding one-second window.
const WINDOW: usize = 5;

/// A sliding one-second window of CPU usage readings, in percent.
#[derive(Debug, Default)]
pub struct CpuWindow {
    readings: VecDeque<f64>,
}

impl CpuWindow {
    pub fn push(&mut self, percent: f64) {
        self.readings.push_back(percent);
        if self.readings.len() > WINDOW {
            self.readings.pop_front();
        }
    }

    /// The Sample (0–100, floored as vtop did), once a full second has been
    /// measured. vtop drew nothing until its first measurement finished.
    pub fn sample(&self) -> Option<u8> {
        if self.readings.len() < WINDOW {
            return None;
        }
        let average = self.readings.iter().sum::<f64>() / WINDOW as f64;
        Some(average.floor().clamp(0.0, 100.0) as u8)
    }
}

pub struct CpuSensor {
    system: System,
    window: CpuWindow,
}

impl CpuSensor {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut system = System::new()?;
        // The first refresh only sets the baseline that usage is measured from.
        system.refresh_cpu_usage();
        Ok(Self {
            system,
            window: CpuWindow::default(),
        })
    }

    /// Call every [`super::CPU_POLL_INTERVAL`].
    pub fn poll(&mut self) {
        self.system.refresh_cpu_usage();
        self.window.push(f64::from(self.system.global_cpu_usage()));
    }

    pub fn sample(&self) -> Option<u8> {
        self.window.sample()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_sample_until_a_full_second_is_measured() {
        let mut window = CpuWindow::default();
        for _ in 0..WINDOW - 1 {
            window.push(50.0);
            assert_eq!(window.sample(), None);
        }
        window.push(50.0);
        assert_eq!(window.sample(), Some(50));
    }

    #[test]
    fn sample_is_the_floored_average_of_the_last_second() {
        let mut window = CpuWindow::default();
        for percent in [100.0, 0.0, 10.0, 20.0, 30.0, 40.0] {
            window.push(percent);
        }
        // (0 + 10 + 20 + 30 + 40) / 5 = 20; the 100 has left the window.
        assert_eq!(window.sample(), Some(20));
        window.push(41.9);
        // (10 + 20 + 30 + 40 + 41.9) / 5 = 28.38
        assert_eq!(window.sample(), Some(28));
    }

    #[test]
    fn real_sensor_produces_a_sample_after_five_polls() {
        let mut sensor = CpuSensor::new().unwrap();
        for _ in 0..WINDOW {
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
            sensor.poll();
        }
        assert!(sensor.sample().is_some_and(|s| s <= 100));
    }
}

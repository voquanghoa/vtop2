//! Memory Chart Samples: used memory as a share of total memory.

use sysinfo::System;

/// `Math.round(100 * used / total)`, as vtop computed it on Linux.
///
/// On macOS vtop used `total / 1024 ^ 2`, where `^` is XOR, and mixed up its
/// units, so its chart sat near 0%. vtop2 uses the same formula on both
/// platforms (docs/adr/0001-sysinfo-instead-of-ps.md).
pub fn memory_percent(used: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    (100.0 * used as f64 / total as f64)
        .round()
        .clamp(0.0, 100.0) as u8
}

pub struct MemorySensor {
    system: System,
}

impl MemorySensor {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut system = System::new()?;
        system.refresh_memory();
        Ok(Self { system })
    }

    /// Call every [`super::MEMORY_POLL_INTERVAL`].
    pub fn poll(&mut self) {
        self.system.refresh_memory();
    }

    pub fn sample(&self) -> Option<u8> {
        Some(memory_percent(
            self.system.used_memory(),
            self.system.total_memory(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_rounded_like_math_round() {
        assert_eq!(memory_percent(0, 100), 0);
        assert_eq!(memory_percent(1, 200), 1); // 0.5 rounds up
        assert_eq!(memory_percent(149, 1000), 15);
        assert_eq!(memory_percent(8, 8), 100);
        assert_eq!(memory_percent(1, 0), 0);
    }

    #[test]
    fn real_sensor_reports_a_plausible_value() {
        let mut sensor = MemorySensor::new().unwrap();
        sensor.poll();
        let sample = sensor.sample().unwrap();
        assert!(sample > 0 && sample <= 100, "{sample}");
    }
}

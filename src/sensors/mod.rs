//! Sensors: where the CPU Chart, Memory Chart, Process List and Overview get
//! their data.
//!
//! Each sensor wraps `sysinfo` (docs/adr/0001-sysinfo-instead-of-ps.md) around
//! a pure function that carries vtop's arithmetic, so that the arithmetic can
//! be tested without a real system.

pub mod cpu;
pub mod machine;
pub mod memory;
pub mod process;

use std::time::Duration;

pub use cpu::CpuSensor;
pub use machine::{Machine, MachineSensor};
pub use memory::MemorySensor;
pub use process::{ProcessGroup, ProcessSample, ProcessSensor, SortColumn, SortOrder, sort_groups};

/// How often vtop polled each sensor.
pub const CPU_POLL_INTERVAL: Duration = Duration::from_millis(200);
pub const MEMORY_POLL_INTERVAL: Duration = Duration::from_millis(200);
pub const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(2000);
/// The Overview's disks, sensors and interfaces change slowly: it reads them
/// with the Process List.
pub const OVERVIEW_POLL_INTERVAL: Duration = PROCESS_POLL_INTERVAL;

/// The operating systems vtop2 supports (docs/adr/0003-linux-and-macos-only.md).
// Each build constructs only its own variant outside tests.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    MacOs,
}

impl Platform {
    #[cfg(target_os = "macos")]
    pub const CURRENT: Platform = Platform::MacOs;
    #[cfg(not(target_os = "macos"))]
    pub const CURRENT: Platform = Platform::Linux;
}

//! Process List data: running processes grouped into Process Groups.

use std::collections::HashMap;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use super::Platform;

/// A Process List column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Command,
    Cpu,
    Count,
    Memory,
}

impl SortColumn {
    /// Left to right, as the Process List shows them.
    pub const ALL: [SortColumn; 4] = [Self::Command, Self::Cpu, Self::Count, Self::Memory];
}

/// Which column orders the Process List, and which way. vtop sorted by CPU
/// or memory, descending; vtop2 can sort by any column either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortOrder {
    pub column: SortColumn,
    pub descending: bool,
}

impl Default for SortOrder {
    fn default() -> Self {
        Self::CPU
    }
}

impl SortOrder {
    /// `[`: busiest first, as vtop's default.
    pub const CPU: SortOrder = SortOrder {
        column: SortColumn::Cpu,
        descending: true,
    };
    /// `]`: largest first.
    pub const MEMORY: SortOrder = SortOrder {
        column: SortColumn::Memory,
        descending: true,
    };

    /// Clicking `column`'s header: the same column flips direction; another
    /// column starts A–Z for Command, largest first for numbers.
    pub fn clicked(self, column: SortColumn) -> SortOrder {
        if column == self.column {
            SortOrder {
                column,
                descending: !self.descending,
            }
        } else {
            SortOrder {
                column,
                descending: column != SortColumn::Command,
            }
        }
    }

    fn compare(self, a: &ProcessGroup, b: &ProcessGroup) -> std::cmp::Ordering {
        let ascending = match self.column {
            SortColumn::Command => a.command.to_lowercase().cmp(&b.command.to_lowercase()),
            SortColumn::Cpu => a.cpu.total_cmp(&b.cpu),
            SortColumn::Count => a.count.cmp(&b.count),
            SortColumn::Memory => a.memory.total_cmp(&b.memory),
        };
        if self.descending {
            ascending.reverse()
        } else {
            ascending
        }
    }
}

/// Sorts `groups` by `sort`. Stable, like V8's `Array.prototype.sort`, so
/// equal values keep the order the processes were listed in.
pub fn sort_groups(groups: &mut [ProcessGroup], sort: SortOrder) {
    groups.sort_by(|a, b| sort.compare(a, b));
}

/// One running process, as the process sensor sees it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcessSample {
    pub pid: u32,
    /// The command name as `ps -o comm` would print it.
    pub command: String,
    /// CPU usage in percent of one core (can exceed 100). In a group's
    /// `processes`, divided by the core count like Group CPU %.
    pub cpu: f64,
    /// Resident memory in percent of total memory.
    pub memory: f64,
    /// For Process Details (not in vtop):
    /// resident memory in bytes,
    pub memory_bytes: u64,
    /// the owner's user name (empty if unknown),
    pub user: String,
    /// start time in seconds since the Unix epoch (0 if unknown),
    pub start_time: u64,
    /// and the full command line (empty if unreadable).
    pub command_line: String,
}

/// One row of the Process List.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcessGroup {
    pub command: String,
    /// Group CPU %, formatted to one decimal place.
    pub cpu_percent: String,
    pub count: usize,
    /// Memory %, formatted to one decimal place.
    pub memory_percent: String,
    /// The processes in this group, used by Kill Group.
    pub pids: Vec<u32>,
    /// The same processes in full, in PID order, for Process Details.
    pub processes: Vec<ProcessSample>,
    /// Unrounded sums, the sort keys.
    pub(crate) cpu: f64,
    pub(crate) memory: f64,
}

impl ProcessGroup {
    /// Kill Group: sends SIGTERM to every process in the group
    /// (docs/adr/0006-kill-group-by-pid.md). Failures, such as processes owned
    /// by another user, are ignored as vtop ignored them.
    pub fn terminate(&self) {
        for &pid in &self.pids {
            // PID 0 is macOS's kernel_task, and kill(0, …) would signal
            // vtop2's own process group instead.
            let Ok(pid) = libc::pid_t::try_from(pid) else {
                continue;
            };
            if pid <= 0 {
                continue;
            }
            // SAFETY: kill only sends a signal; it touches no memory of ours.
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
        }
    }
}

/// The Process Group a command belongs to, as vtop derived it from
/// `ps -o comm`. macOS: the executable's file name. Linux: everything before
/// the first `/`, so that `kworker/0:1` and `kworker/1:2` group as `kworker`.
pub fn group_name(command: &str, platform: Platform) -> &str {
    match platform {
        Platform::MacOs => command.rsplit('/').next().unwrap_or(command),
        Platform::Linux => command.split('/').next().unwrap_or(command),
    }
}

/// Groups processes the way vtop did. Groups appear in the order their first
/// process is listed, and a stable sort by `sort` (descending) keeps that order
/// between equal values. Group CPU % is divided by `cores`, so 100% means every
/// core is fully busy.
pub fn group(
    processes: impl IntoIterator<Item = ProcessSample>,
    platform: Platform,
    cores: usize,
    sort: SortOrder,
) -> Vec<ProcessGroup> {
    let mut groups: Vec<ProcessGroup> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();

    for process in processes {
        let name = group_name(&process.command, platform);
        match index.get(name) {
            Some(&i) => {
                let group = &mut groups[i];
                group.cpu += process.cpu;
                group.memory += process.memory;
                group.count += 1;
                group.pids.push(process.pid);
                group.processes.push(process);
            }
            None => {
                index.insert(name.to_owned(), groups.len());
                groups.push(ProcessGroup {
                    command: name.to_owned(),
                    cpu_percent: String::new(),
                    count: 1,
                    memory_percent: String::new(),
                    pids: vec![process.pid],
                    cpu: process.cpu,
                    memory: process.memory,
                    processes: vec![process],
                });
            }
        }
    }

    let cores = cores.max(1) as f64;
    for group in &mut groups {
        group.cpu_percent = to_fixed_1(group.cpu / cores);
        group.memory_percent = to_fixed_1(group.memory);
        for process in &mut group.processes {
            process.cpu /= cores;
        }
    }

    sort_groups(&mut groups, sort);
    groups
}

/// JavaScript's `x.toFixed(1)` for non-negative `x`.
///
/// Both JavaScript and Rust round the exact binary value. They differ only on
/// an exact tie (`x * 10` ending in exactly .5, which happens when `4x` is an
/// odd integer): JavaScript rounds up, Rust rounds to even. For example,
/// 12.25 gives "12.3" in JavaScript and "12.2" from `format!("{:.1}")`.
fn to_fixed_1(x: f64) -> String {
    let quarters = x * 4.0;
    let is_tie = quarters.fract() == 0.0 && quarters.rem_euclid(2.0) == 1.0;
    if is_tie {
        let tenths = (x * 10.0).ceil() as u64;
        format!("{}.{}", tenths / 10, tenths % 10)
    } else {
        format!("{x:.1}")
    }
}

pub struct ProcessSensor {
    system: System,
    /// User names for Process Details.
    users: sysinfo::Users,
    sort: SortOrder,
    groups: Option<Vec<ProcessGroup>>,
}

impl ProcessSensor {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut system = System::new()?;
        system.refresh_memory();
        system.refresh_cpu_usage();
        Ok(Self {
            system,
            users: sysinfo::Users::new_with_refreshed_list()?,
            sort: SortOrder::default(),
            groups: None,
        })
    }

    pub fn sort(&self) -> SortOrder {
        self.sort
    }

    pub fn set_sort(&mut self, sort: SortOrder) {
        self.sort = sort;
    }

    /// Call every [`super::PROCESS_POLL_INTERVAL`], and right after the Sort
    /// Order changes (vtop re-polled immediately on `c` / `m`).
    pub fn poll(&mut self) {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_exe(UpdateKind::OnlyIfNotSet)
                // For Process Details; read once per process.
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_user(UpdateKind::OnlyIfNotSet)
                .without_tasks(),
        );
        let unknown_user = self.system.processes().values().any(|p| {
            p.user_id()
                .is_some_and(|uid| self.users.get_user_by_id(uid).is_none())
        });
        if unknown_user {
            self.users.refresh();
        }
        let total_memory = self.system.total_memory().max(1) as f64;
        let mut samples: Vec<ProcessSample> = self
            .system
            .processes()
            .values()
            // `ps -e` lists processes, not the threads of a process.
            .filter(|p| p.thread_kind() != Some(sysinfo::ThreadKind::Userland))
            .map(|p| ProcessSample {
                pid: p.pid().as_u32(),
                command: ps_command(p),
                cpu: f64::from(p.cpu_usage()),
                memory: 100.0 * p.memory() as f64 / total_memory,
                memory_bytes: p.memory(),
                user: p
                    .user_id()
                    .and_then(|uid| self.users.get_user_by_id(uid))
                    .map(|user| user.name().to_owned())
                    .unwrap_or_default(),
                start_time: p.start_time(),
                command_line: p
                    .cmd()
                    .iter()
                    .map(|arg| arg.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" "),
            })
            .collect();
        // `ps` lists processes in PID order, which decides the order of ties.
        samples.sort_by_key(|p| p.pid);
        let cores = self.system.cpus().len();
        self.groups = Some(group(samples, Platform::CURRENT, cores, self.sort));
    }

    /// The Process Groups from the last poll; `None` before the first one.
    pub fn groups(&self) -> Option<&[ProcessGroup]> {
        self.groups.as_deref()
    }
}

/// What `ps -o comm` prints for a process. On macOS that is the executable's
/// path, when it is readable; on Linux it is the kernel's command name.
fn ps_command(process: &sysinfo::Process) -> String {
    if Platform::CURRENT == Platform::MacOs
        && let Some(exe) = process.exe()
    {
        return exe.to_string_lossy().into_owned();
    }
    process.name().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(pid: u32, command: &str, cpu: f64, memory: f64) -> ProcessSample {
        ProcessSample {
            pid,
            command: command.to_owned(),
            cpu,
            memory,
            ..ProcessSample::default()
        }
    }

    #[test]
    fn to_fixed_1_matches_javascript() {
        assert_eq!(to_fixed_1(12.25), "12.3");
        assert_eq!(to_fixed_1(1.75), "1.8");
        assert_eq!(to_fixed_1(0.25), "0.3");
        assert_eq!(to_fixed_1(0.15000000000000002), "0.2");
        assert_eq!(to_fixed_1(0.15), "0.1"); // 0.15 is really 0.1499999…
        assert_eq!(to_fixed_1(0.0), "0.0");
        assert_eq!(to_fixed_1(99.96), "100.0");
    }

    #[test]
    fn group_name_per_platform() {
        assert_eq!(group_name("kworker/0:1", Platform::Linux), "kworker");
        assert_eq!(group_name("/usr/libexec/logd", Platform::MacOs), "logd");
        assert_eq!(group_name("zsh", Platform::MacOs), "zsh");
    }

    #[test]
    fn every_column_sorts_both_ways() {
        let row = |command: &str, cpu: f64, count: usize, memory: f64| ProcessGroup {
            command: command.into(),
            cpu_percent: String::new(),
            count,
            memory_percent: String::new(),
            pids: Vec::new(),
            processes: Vec::new(),
            cpu,
            memory,
        };
        let groups = vec![
            row("zsh", 1.0, 3, 0.5),
            row("Finder", 3.0, 1, 0.1),
            row("bash", 2.0, 2, 0.9),
        ];
        let order = |sort: SortOrder| {
            let mut groups = groups.clone();
            sort_groups(&mut groups, sort);
            groups
                .iter()
                .map(|g| g.command.clone())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let by = |column, descending| SortOrder { column, descending };
        assert_eq!(order(SortOrder::CPU), "Finder bash zsh");
        assert_eq!(order(SortOrder::MEMORY), "bash zsh Finder");
        // Command is case-insensitive.
        assert_eq!(order(by(SortColumn::Command, false)), "bash Finder zsh");
        assert_eq!(order(by(SortColumn::Command, true)), "zsh Finder bash");
        assert_eq!(order(by(SortColumn::Count, true)), "zsh bash Finder");
        assert_eq!(order(by(SortColumn::Cpu, false)), "zsh bash Finder");
    }

    #[test]
    fn clicking_a_header_picks_or_flips_the_sort() {
        let sort = SortOrder::CPU;
        assert_eq!(
            sort.clicked(SortColumn::Cpu),
            SortOrder {
                column: SortColumn::Cpu,
                descending: false
            }
        );
        assert_eq!(
            sort.clicked(SortColumn::Command),
            SortOrder {
                column: SortColumn::Command,
                descending: false
            }
        );
        assert_eq!(
            sort.clicked(SortColumn::Count),
            SortOrder {
                column: SortColumn::Count,
                descending: true
            }
        );
        let command = sort.clicked(SortColumn::Command);
        assert!(command.clicked(SortColumn::Command).descending);
    }

    #[test]
    fn groups_keep_their_pids() {
        let groups = group(
            [
                sample(1, "a", 1.0, 1.0),
                sample(2, "b", 0.0, 0.0),
                sample(3, "a", 1.0, 1.0),
            ],
            Platform::Linux,
            1,
            SortOrder::CPU,
        );
        assert_eq!(groups[0].command, "a");
        assert_eq!(groups[0].pids, vec![1, 3]);
        assert_eq!(groups[1].pids, vec![2]);
    }

    #[test]
    fn terminate_signals_every_pid_and_skips_pid_zero() {
        let mut children: Vec<_> = (0..2)
            .map(|_| {
                std::process::Command::new("sleep")
                    .arg("30")
                    .spawn()
                    .unwrap()
            })
            .collect();
        let group = ProcessGroup {
            command: "sleep".into(),
            cpu_percent: "0.0".into(),
            count: 3,
            memory_percent: "0.0".into(),
            pids: vec![0, children[0].id(), children[1].id()],
            processes: Vec::new(),
            cpu: 0.0,
            memory: 0.0,
        };
        group.terminate(); // still running afterwards: pid 0 was not signalled
        for child in &mut children {
            let status = child.wait().unwrap();
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(status.signal(), Some(libc::SIGTERM));
        }
    }

    #[test]
    fn real_sensor_lists_this_test_process() {
        let mut sensor = ProcessSensor::new().unwrap();
        assert!(sensor.groups().is_none());
        sensor.poll();
        let me = std::process::id();
        let groups = sensor.groups().unwrap();
        assert!(groups.iter().any(|g| g.pids.contains(&me)));
        let pids: usize = groups.iter().map(|g| g.count).sum();
        assert!(pids > 1);
    }
}

/// Compares against output of the original vtop code, generated by
/// `tools/reference/process.js` into `tests/fixtures/process.json`.
#[cfg(test)]
mod reference_tests {
    use super::*;
    use serde_json::Value;

    const FIXTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/process.json"
    ));

    #[test]
    fn matches_vtop_process_sensor() {
        let fixtures: Vec<Value> = serde_json::from_str(FIXTURES).unwrap();
        assert!(!fixtures.is_empty());
        for fixture in &fixtures {
            let platform = match fixture["platform"].as_str().unwrap() {
                "darwin" => Platform::MacOs,
                _ => Platform::Linux,
            };
            let sort = match fixture["sort"].as_str().unwrap() {
                "mem" => SortOrder::MEMORY,
                _ => SortOrder::CPU,
            };
            let cores = fixture["cores"].as_u64().unwrap() as usize;
            let processes = fixture["processes"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, p)| ProcessSample {
                    pid: i as u32 + 1,
                    command: p[0].as_str().unwrap().to_owned(),
                    cpu: p[1].as_f64().unwrap(),
                    memory: p[2].as_f64().unwrap(),
                    ..ProcessSample::default()
                });

            let actual: Vec<Value> = group(processes, platform, cores, sort)
                .into_iter()
                .map(|g| serde_json::json!([g.command, g.cpu_percent, g.count, g.memory_percent]))
                .collect();
            let expected = fixture["rows"].as_array().unwrap();
            assert_eq!(
                &actual, expected,
                "{} sorted by {:?}",
                fixture["name"], sort
            );
        }
    }
}

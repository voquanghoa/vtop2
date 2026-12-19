//! What the Overview describes: the machine, its disks, temperature sensors
//! and network interfaces. Everything comes from `sysinfo` without root
//! (docs/adr/0001-sysinfo-instead-of-ps.md), except who is logged in, which
//! `sysinfo` does not know and `utmpx` does.

use std::collections::BTreeSet;
use std::ffi::CStr;
use std::net::IpAddr;
use std::time::Instant;

use sysinfo::{Components, CpuRefreshKind, DiskKind, Disks, MacAddr, Networks, System};

/// One physical disk, as the Overview shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct DiskInfo {
    pub mount_point: String,
    pub file_system: String,
    /// "SSD", "HDD", or empty when unknown.
    pub kind: String,
    pub removable: bool,
    pub total: u64,
    pub available: u64,
    /// Bytes a second read and written, over the last poll.
    pub read_per_second: u64,
    pub written_per_second: u64,
}

impl DiskInfo {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }
}

/// One network interface that has an address.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkInfo {
    pub name: String,
    /// Empty when the interface has none (a loopback or a tunnel).
    pub mac: String,
    /// Each address with its prefix, such as `192.168.1.5/24`.
    pub addresses: Vec<String>,
}

/// Everything the Overview shows, read at one moment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    pub hostname: String,
    pub os: String,
    pub kernel: String,
    pub arch: String,
    /// The local time the machine booted, as `YYYY-MM-DD HH:MM`.
    pub booted: String,
    /// Seconds since the machine booted.
    pub uptime: u64,
    /// Different users logged in; `None` when `utmpx` lists nobody, as on
    /// musl, whose `utmpx` functions do nothing.
    pub users: Option<usize>,
    pub cpu_brand: String,
    pub cpu_vendor: String,
    pub physical_cores: Option<usize>,
    pub threads: usize,
    /// MHz; 0 when the OS does not tell (most Apple Silicon Macs).
    pub frequency: u64,
    pub memory_total: u64,
    pub memory_used: u64,
    pub memory_available: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    /// (label, °C), hottest first.
    pub temperatures: Vec<(String, f32)>,
    pub disks: Vec<DiskInfo>,
    pub networks: Vec<NetworkInfo>,
}

impl Machine {
    /// The hottest sensor that belongs to the CPU, in °C.
    pub fn cpu_temperature(&self) -> Option<f32> {
        const CPU_WORDS: [&str; 7] = ["cpu", "core", "package", "tdie", "tctl", "soc", "die"];
        self.temperatures
            .iter()
            .filter(|(label, _)| {
                let label = label.to_lowercase();
                CPU_WORDS.iter().any(|word| label.contains(word))
            })
            .map(|(_, celsius)| *celsius)
            .reduce(f32::max)
    }
}

/// File systems that are not a physical disk.
const VIRTUAL_FILE_SYSTEMS: [&str; 12] = [
    "tmpfs",
    "devtmpfs",
    "ramfs",
    "overlay",
    "squashfs",
    "proc",
    "sysfs",
    "efivarfs",
    "nsfs",
    "autofs",
    "devfs",
    "fuse.snapfuse",
];

/// The whole disk a macOS device belongs to: `/dev/disk3s1s1` is on `disk3`.
fn whole_disk(device: &str) -> Option<&str> {
    let name = device.strip_prefix("/dev/")?;
    let number = name.strip_prefix("disk")?;
    let end = number
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(number.len());
    (end > 0).then(|| &name[..4 + end])
}

/// The whole disks of the attached disk images (`.dmg` files, Xcode's
/// simulator runtimes), from the `dev-entry`s of `hdiutil info -plist`. An
/// APFS image lists its synthesized container disk too.
// Only macOS has disk images to look up; tests run it everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn image_disks(plist: &str) -> BTreeSet<String> {
    plist
        .split("<key>dev-entry</key>")
        .skip(1)
        .filter_map(|rest| {
            let value = rest.trim_start().strip_prefix("<string>")?;
            let device = &value[..value.find("</string>")?];
            whole_disk(device).map(str::to_owned)
        })
        .collect()
}

/// Keeps the physical disks, once each, at the shortest mount point. The
/// APFS volumes of one container share its space, so they are one disk: the
/// container's whole disk. Other mounts of one device (bind mounts, btrfs
/// subvolumes) are one disk too. Disk images (on `images`), loop devices, snaps and virtual file systems
/// are left out. Each disk comes with its device, such as `/dev/disk3s1s1`.
pub fn physical_disks(
    mut disks: Vec<(String, DiskInfo)>,
    images: &BTreeSet<String>,
) -> Vec<DiskInfo> {
    disks.retain(|(device, disk)| {
        disk.total > 0
            && !device.starts_with("/dev/loop")
            && !whole_disk(device).is_some_and(|whole| images.contains(whole))
            && !VIRTUAL_FILE_SYSTEMS.contains(&disk.file_system.as_str())
    });
    disks.sort_by(|(_, a), (_, b)| {
        (a.mount_point.len(), &a.mount_point).cmp(&(b.mount_point.len(), &b.mount_point))
    });
    let mut seen = BTreeSet::new();
    disks
        .into_iter()
        .filter(|(device, disk)| {
            let whole = whole_disk(device).filter(|_| disk.file_system == "apfs");
            seen.insert(whole.unwrap_or(device).to_owned())
        })
        .map(|(_, disk)| disk)
        .collect()
}

/// `seconds` since the Unix epoch as local `YYYY-MM-DD HH:MM`.
fn local_date_time(seconds: u64) -> String {
    // SAFETY: `localtime_r` only writes to the `tm` passed in.
    unsafe {
        let time = seconds as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return String::new();
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min
        )
    }
}

/// How many different users are logged in, from `utmpx`.
fn logged_in_users() -> Option<usize> {
    let mut names = BTreeSet::new();
    // SAFETY: the utmpx functions are only called from this thread, and each
    // entry is read before the next call replaces it.
    unsafe {
        libc::setutxent();
        loop {
            let entry = libc::getutxent();
            if entry.is_null() {
                break;
            }
            if (*entry).ut_type == libc::USER_PROCESS {
                let name = CStr::from_ptr((*entry).ut_user.as_ptr());
                names.insert(name.to_string_lossy().into_owned());
            }
        }
        libc::endutxent();
    }
    (!names.is_empty()).then_some(names.len())
}

/// The MAC address, or empty when the OS hides it: macOS reports
/// `02:00:00:00:00:00` for every interface to processes it does not trust.
fn mac(address: MacAddr) -> String {
    if address.is_unspecified() || address.0 == [2, 0, 0, 0, 0, 0] {
        String::new()
    } else {
        address.to_string()
    }
}

/// Addresses other machines can reach: not loopback, not IPv6 link-local.
fn reachable(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_link_local(),
        IpAddr::V6(v6) => !v6.is_loopback() && (v6.segments()[0] & 0xffc0) != 0xfe80,
    }
}

/// The device a disk is mounted from. On macOS `sysinfo` names the volume
/// instead, so ask `statfs`.
#[cfg(target_os = "macos")]
fn device(disk: &sysinfo::Disk) -> String {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(disk.mount_point().as_os_str().as_bytes()) else {
        return String::new();
    };
    // SAFETY: `statfs` only writes to the struct passed in, and
    // `f_mntfromname` is NUL-terminated.
    unsafe {
        let mut stat: libc::statfs = std::mem::zeroed();
        if libc::statfs(path.as_ptr(), &mut stat) != 0 {
            return String::new();
        }
        CStr::from_ptr(stat.f_mntfromname.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(not(target_os = "macos"))]
fn device(disk: &sysinfo::Disk) -> String {
    disk.name().to_string_lossy().into_owned()
}

/// The whole disks of the attached disk images. Linux has none: an image
/// there is a loop device.
#[cfg(target_os = "macos")]
fn attached_images() -> BTreeSet<String> {
    std::process::Command::new("/usr/bin/hdiutil")
        .args(["info", "-plist"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| image_disks(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
fn attached_images() -> BTreeSet<String> {
    BTreeSet::new()
}

pub struct MachineSensor {
    system: System,
    disks: Disks,
    components: Components,
    networks: Networks,
    /// When the disks were last read; `None` before the first poll, when
    /// `sysinfo`'s byte counts are totals since boot, not since a poll.
    last_poll: Option<Instant>,
    /// The mount points the disk images were looked up for: `hdiutil` runs
    /// again only when they change.
    mounts: Vec<String>,
    images: BTreeSet<String>,
    machine: Machine,
}

impl MachineSensor {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut system = System::new()?;
        system.refresh_cpu_list(CpuRefreshKind::nothing().with_frequency());
        let mut sensor = Self {
            system,
            disks: Disks::new_with_refreshed_list()?,
            components: Components::new_with_refreshed_list()?,
            networks: Networks::new_with_refreshed_list()?,
            last_poll: None,
            mounts: Vec::new(),
            images: BTreeSet::new(),
            machine: Machine {
                hostname: System::host_name().unwrap_or_default(),
                os: System::long_os_version().unwrap_or_default(),
                kernel: System::kernel_long_version().unwrap_or_default(),
                arch: System::cpu_arch(),
                booted: System::boot_time().map(local_date_time).unwrap_or_default(),
                physical_cores: System::physical_core_count().ok(),
                ..Machine::default()
            },
        };
        sensor.read();
        Ok(sensor)
    }

    /// Call every [`super::OVERVIEW_POLL_INTERVAL`].
    pub fn poll(&mut self) {
        self.system
            .refresh_cpu_specifics(CpuRefreshKind::nothing().with_frequency());
        self.disks.refresh(true);
        self.components.refresh(true);
        self.networks.refresh(true);
        self.read();
    }

    /// Seconds since boot, which the Overview counts every second.
    pub fn uptime() -> u64 {
        System::uptime().unwrap_or_default()
    }

    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    fn read(&mut self) {
        self.system.refresh_memory();
        let seconds = self.last_poll.map(|t| t.elapsed().as_secs_f64().max(0.001));
        self.last_poll = Some(Instant::now());
        let per_second = |bytes: u64| seconds.map_or(0, |s| (bytes as f64 / s) as u64);

        let cpus = self.system.cpus();
        let machine = &mut self.machine;
        machine.uptime = Self::uptime();
        machine.users = logged_in_users();
        machine.cpu_brand = cpus
            .first()
            .map(|c| c.brand().trim().to_owned())
            .unwrap_or_default();
        machine.cpu_vendor = cpus
            .first()
            .map(|c| c.vendor_id().to_owned())
            .unwrap_or_default();
        machine.threads = cpus.len();
        machine.frequency = cpus.iter().map(|c| c.frequency()).max().unwrap_or(0);
        machine.memory_total = self.system.total_memory();
        machine.memory_used = self.system.used_memory();
        machine.memory_available = self.system.available_memory();
        machine.swap_total = self.system.total_swap();
        machine.swap_used = self.system.used_swap();

        let mut temperatures: Vec<(String, f32)> = self
            .components
            .iter()
            .filter_map(|c| Some((c.label().to_owned(), c.temperature()?)))
            .filter(|(_, celsius)| celsius.is_finite() && *celsius > 0.0)
            .collect();
        temperatures.sort_by(|a, b| b.1.total_cmp(&a.1));
        machine.temperatures = temperatures;

        let mounts: Vec<String> = self
            .disks
            .iter()
            .map(|d| d.mount_point().to_string_lossy().into_owned())
            .collect();
        if mounts != self.mounts {
            self.images = attached_images();
            self.mounts = mounts;
        }
        let machine = &mut self.machine;
        machine.disks = physical_disks(
            self.disks
                .iter()
                .map(|d| {
                    let usage = d.usage();
                    let info = DiskInfo {
                        mount_point: d.mount_point().to_string_lossy().into_owned(),
                        file_system: d.file_system().to_string_lossy().into_owned(),
                        kind: match d.kind() {
                            DiskKind::SSD => "SSD".to_owned(),
                            DiskKind::HDD => "HDD".to_owned(),
                            DiskKind::Unknown(_) => String::new(),
                        },
                        removable: d.is_removable(),
                        total: d.total_space(),
                        available: d.available_space(),
                        read_per_second: per_second(usage.read_bytes),
                        written_per_second: per_second(usage.written_bytes),
                    };
                    (device(d), info)
                })
                .collect(),
            &self.images,
        );

        let mut networks: Vec<NetworkInfo> = self
            .networks
            .iter()
            .map(|(name, data)| NetworkInfo {
                name: name.to_string_lossy().into_owned(),
                mac: mac(data.mac_address()),
                addresses: data
                    .ip_networks()
                    .iter()
                    .filter(|n| reachable(n.addr))
                    .map(ToString::to_string)
                    .collect(),
            })
            .filter(|n| !n.addresses.is_empty())
            .collect();
        networks.sort_by(|a, b| a.name.cmp(&b.name));
        machine.networks = networks;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(mount: &str, fs: &str, total: u64, available: u64) -> DiskInfo {
        DiskInfo {
            mount_point: mount.into(),
            file_system: fs.into(),
            kind: "SSD".into(),
            removable: false,
            total,
            available,
            read_per_second: 0,
            written_per_second: 0,
        }
    }

    #[test]
    fn apfs_volumes_of_one_container_are_one_disk() {
        let disks = physical_disks(
            vec![
                // Free space read a moment apart differs a little.
                (
                    "/dev/disk3s5".into(),
                    disk("/System/Volumes/Data", "apfs", 1000, 401),
                ),
                ("/dev/disk3s1s1".into(), disk("/", "apfs", 1000, 400)),
                (
                    "/dev/disk3s6".into(),
                    disk("/System/Volumes/VM", "apfs", 1000, 399),
                ),
                (
                    "/dev/disk5s1".into(),
                    disk("/Volumes/Backup", "apfs", 500, 100),
                ),
                // Two partitions of one disk that are not APFS are two disks.
                ("/dev/disk6s1".into(), disk("/Volumes/A", "hfs", 500, 100)),
                ("/dev/disk6s2".into(), disk("/Volumes/B", "exfat", 500, 100)),
            ],
            &BTreeSet::new(),
        );
        let mounts: Vec<_> = disks.iter().map(|d| d.mount_point.as_str()).collect();
        assert_eq!(mounts, ["/", "/Volumes/A", "/Volumes/B", "/Volumes/Backup"]);
    }

    #[test]
    fn mounts_of_one_linux_device_are_one_disk() {
        let disks = physical_disks(
            vec![
                ("/dev/sda2".into(), disk("/", "btrfs", 1000, 400)),
                ("/dev/sda2".into(), disk("/home", "btrfs", 1000, 401)),
                ("/dev/sda1".into(), disk("/boot", "ext4", 100, 40)),
            ],
            &BTreeSet::new(),
        );
        let mounts: Vec<_> = disks.iter().map(|d| d.mount_point.as_str()).collect();
        assert_eq!(mounts, ["/", "/boot"]);
    }

    #[test]
    fn virtual_and_loop_disks_are_left_out() {
        let disks = physical_disks(
            vec![
                ("/dev/nvme0n1p2".into(), disk("/", "ext4", 1000, 400)),
                ("tmpfs".into(), disk("/run", "tmpfs", 10, 9)),
                ("/dev/loop3".into(), disk("/snap/core/1", "squashfs", 60, 0)),
                ("/dev/loop4".into(), disk("/mnt/img", "ext4", 70, 1)),
                ("empty".into(), disk("/boot/efi", "vfat", 0, 0)),
            ],
            &BTreeSet::new(),
        );
        assert_eq!(disks.len(), 1);
        assert_eq!(disks[0].mount_point, "/");
    }

    #[test]
    fn disk_images_are_left_out() {
        let plist = "<dict><key>dev-entry</key>\n\t<string>/dev/disk16</string>\n\
            <key>dev-entry</key><string>/dev/disk16s1</string>\n\
            <key>dev-entry</key> <string>/dev/disk18s1</string>\n\
            <key>image-path</key><string>/Users/me/a.dmg</string></dict>";
        let images = image_disks(plist);
        assert_eq!(
            images,
            BTreeSet::from(["disk16".to_owned(), "disk18".to_owned()])
        );
        let disks = physical_disks(
            vec![
                ("/dev/disk3s1s1".into(), disk("/", "apfs", 1000, 400)),
                (
                    "/dev/disk16s1".into(),
                    disk("/Volumes/Cleanly", "hfs", 30, 1),
                ),
                (
                    "/dev/disk18s1".into(),
                    disk("/Volumes/PetPeek", "apfs", 40, 2),
                ),
                ("/dev/disk1s3".into(), disk("/Volumes/USB", "exfat", 50, 3)),
            ],
            &images,
        );
        let mounts: Vec<_> = disks.iter().map(|d| d.mount_point.as_str()).collect();
        assert_eq!(mounts, ["/", "/Volumes/USB"]);
    }

    #[test]
    fn whole_disk_drops_the_slices() {
        assert_eq!(whole_disk("/dev/disk3s1s1"), Some("disk3"));
        assert_eq!(whole_disk("/dev/disk18"), Some("disk18"));
        assert_eq!(whole_disk("/dev/nvme0n1p2"), None);
        assert_eq!(whole_disk("/dev/disk"), None);
    }

    #[test]
    fn cpu_temperature_is_the_hottest_cpu_sensor() {
        let machine = Machine {
            temperatures: vec![
                ("GPU".into(), 80.0),
                ("CPU Package".into(), 61.0),
                ("Core 0".into(), 65.0),
                ("NVMe".into(), 40.0),
            ],
            ..Machine::default()
        };
        assert_eq!(machine.cpu_temperature(), Some(65.0));
        assert_eq!(Machine::default().cpu_temperature(), None);
    }

    #[test]
    fn only_reachable_addresses_are_shown() {
        assert!(reachable("192.168.1.5".parse().unwrap()));
        assert!(reachable("2001:db8::1".parse().unwrap()));
        assert!(!reachable("127.0.0.1".parse().unwrap()));
        assert!(!reachable("::1".parse().unwrap()));
        assert!(!reachable("fe80::1".parse().unwrap()));
        assert!(!reachable("169.254.3.4".parse().unwrap()));
    }

    #[test]
    fn a_hidden_mac_address_is_left_out() {
        assert_eq!(mac(MacAddr([2, 0, 0, 0, 0, 0])), "");
        assert_eq!(mac(MacAddr([0; 6])), "");
        assert_eq!(
            mac(MacAddr([0xa4, 0x83, 0xe7, 1, 2, 3])),
            "a4:83:e7:01:02:03"
        );
    }

    #[test]
    fn real_sensor_reads_the_machine() {
        let sensor = MachineSensor::new().unwrap();
        let machine = sensor.machine();
        assert!(machine.memory_total > 0);
        assert!(machine.threads > 0);
        assert!(!machine.disks.is_empty());
        assert!(MachineSensor::uptime() > 0);
    }
}

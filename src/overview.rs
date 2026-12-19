//! The Overview's text: what it says about the Machine, line by line, for a
//! given width. Sizes follow the operating system's own settings
//! (docs/adr/0012-overview-sizes-follow-the-os.md).

use crate::sensors::Platform;
use crate::sensors::machine::{DiskInfo, Machine};

/// The narrowest and lowest terminal that still shows the Overview beside the
/// CPU Chart: its box then has 32 columns and 4 rows inside.
pub const MIN_COLS: u16 = 64;
pub const MIN_ROWS: u16 = 12;

/// The label column of the Overview's lines.
const LABEL_WIDTH: usize = 10;
/// The label column of the Full Screen Overview's lines.
const FULL_LABEL_WIDTH: usize = 13;

/// One line of the Overview. Plain text, never tags, so that names from the
/// system cannot change how it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    /// A fill bar in the text: its first character and how many of its
    /// characters are filled, to colour them.
    pub bar: Option<(usize, usize)>,
    /// A section heading of the Full Screen Overview, drawn in bold.
    pub heading: bool,
}

impl Line {
    fn new(text: String) -> Self {
        Line {
            text,
            bar: None,
            heading: false,
        }
    }
}

/// Seconds as `3d 04:12` (days, hours, minutes), or `04:12` within a day.
pub fn uptime(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3600 % 24, seconds / 60 % 60);
    if days > 0 {
        format!("{days}d {hours:02}:{minutes:02}")
    } else {
        format!("{hours:02}:{minutes:02}")
    }
}

/// `value` with three significant digits at most and no trailing zeros, as
/// the OS writes sizes: `994`, `80.5`, `1.25`, `16`.
fn number(value: f64) -> String {
    let text = if value >= 99.95 {
        format!("{value:.0}")
    } else if value >= 9.995 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    };
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// The unit (its power and name) that `bytes` reads best in.
fn unit(bytes: u64, base: f64, names: [&'static str; 5]) -> (f64, &'static str) {
    let mut scale = 1.0;
    let mut name = names[0];
    for next in &names[1..] {
        if (bytes as f64) < scale * base {
            break;
        }
        scale *= base;
        name = next;
    }
    (scale, name)
}

/// Disk sizes, decimal as macOS and GNOME show them: 1 GB is 10⁹ bytes.
pub fn disk_size(bytes: u64) -> String {
    let (scale, name) = unit(bytes, 1000.0, ["B", "KB", "MB", "GB", "TB"]);
    format!("{} {name}", number(bytes as f64 / scale))
}

/// Memory sizes, binary as the OS shows them: `GB` on macOS (About This Mac)
/// and `GiB` on Linux (GNOME Settings).
pub fn memory_size(bytes: u64, platform: Platform) -> String {
    let names = match platform {
        Platform::MacOs => ["B", "KB", "MB", "GB", "TB"],
        Platform::Linux => ["B", "KiB", "MiB", "GiB", "TiB"],
    };
    let (scale, name) = unit(bytes, 1024.0, names);
    format!("{} {name}", number(bytes as f64 / scale))
}

/// `used/total unit`, both in the unit `total` reads best in.
fn disk_pair(used: u64, total: u64) -> String {
    let (scale, name) = unit(total, 1000.0, ["B", "KB", "MB", "GB", "TB"]);
    format!(
        "{}/{} {name}",
        number(used as f64 / scale),
        number(total as f64 / scale)
    )
}

/// `text` cut to `width` characters, with `…` where it was cut.
fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut cut: String = text.chars().take(width - 1).collect();
    cut.push('…');
    cut
}

/// A labelled line: ` label     value`, cut to `width`.
fn labelled(label: &str, label_width: usize, value: &str, width: usize) -> Line {
    let indent = if label_width == FULL_LABEL_WIDTH {
        "   "
    } else {
        " "
    };
    Line::new(fit(&format!("{indent}{label:<label_width$}{value}"), width))
}

/// One line per disk: its mount point, a fill bar and `used/total`, and in
/// full screen the percentage, in columns shared by every disk so the bars
/// line up. `first` starts the first line and `rest` the others; both are
/// as wide. The bars are left out when there is no room for them.
fn disk_lines(
    first: &str,
    rest: &str,
    disks: &[DiskInfo],
    width: usize,
    percent: bool,
) -> Vec<Line> {
    let fraction = |disk: &DiskInfo| {
        if disk.total == 0 {
            0.0
        } else {
            disk.used() as f64 / disk.total as f64
        }
    };
    let sizes: Vec<String> = disks
        .iter()
        .map(|disk| {
            let mut sizes = disk_pair(disk.used(), disk.total);
            if percent {
                sizes.push_str(&format!(" {:>3.0}%", fraction(disk) * 100.0));
            }
            sizes
        })
        .collect();
    let sizes_width = sizes.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    let longest_mount = disks
        .iter()
        .map(|d| d.mount_point.chars().count())
        .max()
        .unwrap_or(0);
    let prefix_width = first.chars().count();
    // A space after the mount point, after the bar and before the border.
    let room = width.saturating_sub(prefix_width + sizes_width + 3);
    let mount_width = longest_mount.min(room / 2).max(1);
    let bar_width = room.saturating_sub(mount_width);
    disks
        .iter()
        .zip(&sizes)
        .enumerate()
        .map(|(i, (disk, sizes))| {
            let prefix = if i == 0 { first } else { rest };
            if bar_width < 4 {
                return Line::new(fit(&format!("{prefix}{} {sizes}", disk.mount_point), width));
            }
            let mount = fit(&disk.mount_point, mount_width);
            let filled = ((fraction(disk) * bar_width as f64).round() as usize).min(bar_width);
            let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_width - filled));
            Line {
                text: format!("{prefix}{mount:<mount_width$} {bar} {sizes:>sizes_width$}"),
                bar: Some((prefix_width + mount_width + 1, filled)),
                heading: false,
            }
        })
        .collect()
}

/// `n` with an English plural: `1 core`, `12 cores`.
fn count(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// The CPU's cores and threads, as `10 cores · 10 threads`.
fn cores(machine: &Machine) -> String {
    match machine.physical_cores {
        Some(cores) => format!(
            "{} · {}",
            count(cores, "core"),
            count(machine.threads, "thread")
        ),
        None => count(machine.threads, "thread"),
    }
}

fn celsius(value: f32) -> String {
    format!("{value:.0} °C")
}

/// Bytes a second, decimal like disk sizes.
fn rate(bytes: u64) -> String {
    format!("{}/s", disk_size(bytes))
}

/// The Overview beside the CPU Chart, `width` characters wide.
pub fn lines(machine: &Machine, processes: usize, width: usize, platform: Platform) -> Vec<Line> {
    let label = |label: &str, value: &str| labelled(label, LABEL_WIDTH, value, width);
    let blank = " ".repeat(LABEL_WIDTH + 1);
    let mut lines = vec![
        label("Uptime", &uptime(machine.uptime)),
        label("CPU", &machine.cpu_brand),
        Line::new(fit(&format!("{blank}{}", cores(machine)), width)),
    ];
    if let Some(temperature) = machine.cpu_temperature() {
        lines.push(label("Temp", &celsius(temperature)));
    }
    lines.push(label(
        "Memory",
        &format!(
            "{} · swap {}",
            memory_size(machine.memory_total, platform),
            memory_size(machine.swap_total, platform)
        ),
    ));
    lines.push(label("Processes", &processes.to_string()));
    let first = format!(" {:<LABEL_WIDTH$}", "Disk");
    lines.extend(disk_lines(&first, &blank, &machine.disks, width, false));
    lines
}

/// The Full Screen Overview, `width` characters wide.
pub fn full_lines(
    machine: &Machine,
    processes: usize,
    width: usize,
    platform: Platform,
) -> Vec<Line> {
    let label = |label: &str, value: &str| labelled(label, FULL_LABEL_WIDTH, value, width);
    let heading = |text: &str| Line {
        text: format!(" {text}"),
        bar: None,
        heading: true,
    };
    let blank = " ".repeat(FULL_LABEL_WIDTH + 3);
    let more = |text: &str| Line::new(fit(&format!("{blank}{text}"), width));
    let memory = |bytes| memory_size(bytes, platform);

    let mut lines = vec![
        heading("System"),
        label("Host", &machine.hostname),
        label("OS", &machine.os),
        label("Kernel", &machine.kernel),
        label("Architecture", &machine.arch),
        label("Booted", &machine.booted),
        label("Uptime", &uptime(machine.uptime)),
        label("Processes", &processes.to_string()),
    ];
    if let Some(users) = machine.users {
        lines.push(label("Users", &users.to_string()));
    }
    lines.extend([
        Line::new(String::new()),
        heading("CPU"),
        label("Model", &machine.cpu_brand),
        label("Vendor", &machine.cpu_vendor),
        label("Cores", &cores(machine)),
    ]);
    if machine.frequency > 0 {
        lines.push(label("Frequency", &format!("{} MHz", machine.frequency)));
    }
    lines.extend([
        Line::new(String::new()),
        heading("Memory"),
        label("Total", &memory(machine.memory_total)),
        label("Used", &memory(machine.memory_used)),
        label("Free", &memory(machine.memory_available)),
        label(
            "Swap",
            &format!(
                "{} of {}",
                memory(machine.swap_used),
                memory(machine.swap_total)
            ),
        ),
    ]);
    if !machine.temperatures.is_empty() {
        lines.push(Line::new(String::new()));
        lines.push(heading("Temperatures"));
        for (name, value) in &machine.temperatures {
            lines.push(label(&fit(name, FULL_LABEL_WIDTH - 1), &celsius(*value)));
        }
    }
    if !machine.disks.is_empty() {
        lines.push(Line::new(String::new()));
        lines.push(heading("Disks"));
        let bars = disk_lines("   ", "   ", &machine.disks, width, true);
        for (disk, bar) in machine.disks.iter().zip(bars) {
            lines.push(bar);
            let mut about = vec![disk.file_system.clone()];
            if !disk.kind.is_empty() {
                about.push(disk.kind.clone());
            }
            if disk.removable {
                about.push("removable".to_owned());
            }
            about.push(format!(
                "read {} · write {}",
                rate(disk.read_per_second),
                rate(disk.written_per_second)
            ));
            lines.push(Line::new(fit(
                &format!("     {}", about.join(" · ")),
                width,
            )));
        }
    }
    if !machine.networks.is_empty() {
        lines.push(Line::new(String::new()));
        lines.push(heading("Network"));
        for network in &machine.networks {
            let first = if network.mac.is_empty() {
                network.addresses[0].clone()
            } else {
                network.mac.clone()
            };
            lines.push(label(&fit(&network.name, FULL_LABEL_WIDTH - 1), &first));
            let rest = if network.mac.is_empty() {
                &network.addresses[1..]
            } else {
                &network.addresses[..]
            };
            for address in rest {
                lines.push(more(address));
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> Machine {
        Machine {
            hostname: "mbp".into(),
            os: "macOS 15.2".into(),
            kernel: "Darwin 24.2.0".into(),
            arch: "arm64".into(),
            booted: "2026-12-18 09:15".into(),
            uptime: 3 * 86_400 + 4 * 3600 + 12 * 60 + 30,
            users: Some(1),
            cpu_brand: "Apple M1 Pro".into(),
            cpu_vendor: "Apple".into(),
            physical_cores: Some(10),
            threads: 10,
            frequency: 0,
            memory_total: 16 << 30,
            memory_used: 10 << 30,
            memory_available: 6 << 30,
            swap_total: 2 << 30,
            swap_used: 1 << 30,
            temperatures: vec![("PMU tdie1".into(), 51.4)],
            disks: vec![DiskInfo {
                mount_point: "/".into(),
                file_system: "apfs".into(),
                kind: "SSD".into(),
                removable: false,
                total: 994_662_584_320,
                available: 582_000_000_000,
                read_per_second: 1_200_000,
                written_per_second: 300_000,
            }],
            networks: Vec::new(),
        }
    }

    #[test]
    fn uptime_shows_days_hours_and_minutes() {
        assert_eq!(uptime(59), "00:00");
        assert_eq!(uptime(3 * 3600 + 5 * 60), "03:05");
        assert_eq!(uptime(86_400 * 12 + 60), "12d 00:01");
    }

    #[test]
    fn disks_are_decimal_and_memory_is_binary() {
        assert_eq!(disk_size(994_662_584_320), "995 GB");
        assert_eq!(disk_size(1_000_000_000_000), "1 TB");
        assert_eq!(disk_size(80_500_000_000), "80.5 GB");
        assert_eq!(disk_size(512), "512 B");
        assert_eq!(memory_size(16 << 30, Platform::MacOs), "16 GB");
        assert_eq!(memory_size(16 << 30, Platform::Linux), "16 GiB");
        assert_eq!(memory_size(1536 << 20, Platform::Linux), "1.5 GiB");
        assert_eq!(disk_pair(412_000_000_000, 994_662_584_320), "412/995 GB");
    }

    #[test]
    fn overview_fits_its_box() {
        let lines = lines(&machine(), 612, 38, Platform::MacOs);
        let text: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            text,
            [
                " Uptime    3d 04:12",
                " CPU       Apple M1 Pro",
                "           10 cores · 10 threads",
                " Temp      51 °C",
                " Memory    16 GB · swap 2 GB",
                " Processes 612",
                " Disk      / █████░░░░░░░░ 413/995 GB",
            ]
        );
        for line in &lines {
            assert!(line.text.chars().count() <= 38, "{}", line.text);
        }
        assert_eq!(lines[6].bar, Some((13, 5)));
    }

    #[test]
    fn the_bars_of_every_disk_line_up() {
        let mut m = machine();
        let mut backup = m.disks[0].clone();
        backup.mount_point = "/Volumes/Backup".into();
        backup.total = 275_000_000;
        backup.available = 3_000_000;
        m.disks.push(backup);
        let lines = lines(&m, 1, 48, Platform::MacOs);
        assert_eq!(
            lines[6].text,
            " Disk      /            █████░░░░░░░ 413/995 GB"
        );
        assert_eq!(
            lines[7].text,
            "           /Volumes/Ba… ████████████ 272/275 MB"
        );
        assert_eq!(lines[6].bar.unwrap().0, lines[7].bar.unwrap().0);
    }

    #[test]
    fn a_narrow_box_drops_the_bar_and_cuts_long_names() {
        let mut m = machine();
        m.cpu_brand = "Intel(R) Core(TM) i9-9980HK CPU @ 2.40GHz".into();
        let lines = lines(&m, 1, 24, Platform::Linux);
        assert_eq!(lines[1].text, " CPU       Intel(R) Cor…");
        assert_eq!(lines[6].text, " Disk      / 413/995 GB");
        assert_eq!(lines[6].bar, None);
    }

    #[test]
    fn full_screen_hides_an_unknown_frequency_and_shows_disk_details() {
        let lines = full_lines(&machine(), 612, 80, Platform::MacOs);
        let text: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert!(!text.iter().any(|l| l.contains("Frequency")));
        assert!(text.contains(&"   Booted       2026-12-18 09:15"));
        assert!(text.contains(&"   Users        1"));
        assert!(text.contains(&"     apfs · SSD · read 1.2 MB/s · write 300 KB/s"));
        assert!(
            text.iter()
                .any(|l| l.starts_with("   / ") && l.ends_with("413/995 GB  41%"))
        );
        let mut m = machine();
        m.frequency = 3228;
        m.users = None;
        let lines = full_lines(&m, 612, 80, Platform::MacOs);
        assert!(lines.iter().any(|l| l.text == "   Frequency    3228 MHz"));
        assert!(!lines.iter().any(|l| l.text.contains("Users")));
    }

    #[test]
    fn full_screen_lists_each_interface() {
        let mut m = machine();
        m.networks = vec![crate::sensors::machine::NetworkInfo {
            name: "en0".into(),
            mac: "a4:83:e7:01:02:03".into(),
            addresses: vec!["192.168.1.5/24".into()],
        }];
        let lines = full_lines(&m, 1, 60, Platform::Linux);
        let text: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        let at = text.iter().position(|l| *l == " Network").unwrap();
        assert_eq!(text[at + 1], "   en0          a4:83:e7:01:02:03");
        assert_eq!(text[at + 2], "                192.168.1.5/24");
    }
}

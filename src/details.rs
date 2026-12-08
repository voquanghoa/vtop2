//! Process Details (Enter): a popup about the selected Process Group: its
//! totals, then one row per process, with a Kill button. Not in vtop.

use std::ops::Range;

use crate::sensors::ProcessSample;

/// The buttons, in the Footer's style.
pub const KILL: (&str, &str) = ("⌫", "Kill");
pub const CLOSE: (&str, &str) = ("Esc", "Close");
const BUTTON_GAP: i32 = 4;

/// Widest the popup gets, borders included.
const MAX_WIDTH: i32 = 100;

/// Rows around the process rows: top border, totals, blank line, column
/// header, then blank line, buttons and bottom border.
const ABOVE: i32 = 4;
const BELOW: i32 = 3;

/// The process table's columns: (title, width); Command takes the rest.
pub const COLUMNS: [(&str, usize); 5] = [
    ("PID", 8),
    ("User", 12),
    ("CPU %", 7),
    ("Memory", 9),
    ("Started", 9),
];

/// Where the popup sits for `processes` rows: centred, clipped to the
/// screen. Returns (left, top, width, height), borders included.
pub fn area(cols: u16, rows: u16, processes: usize) -> (i32, i32, i32, i32) {
    let (cols, rows) = (i32::from(cols), i32::from(rows));
    let width = MAX_WIDTH.min(cols - 4).max(cols.min(20));
    let wanted = ABOVE + BELOW + (processes as i32).max(1);
    let height = wanted.min(rows - 2).max(ABOVE + BELOW + 1).min(rows);
    (
        ((cols - width) / 2).max(0),
        ((rows - height) / 2).max(0),
        width,
        height,
    )
}

/// Process rows visible at once.
pub fn visible_rows(cols: u16, rows: u16, processes: usize) -> usize {
    (area(cols, rows, processes).3 - ABOVE - BELOW).max(1) as usize
}

/// The first process row's screen row.
pub fn first_row(cols: u16, rows: u16, processes: usize) -> i32 {
    area(cols, rows, processes).1 + ABOVE
}

fn button_width((key, label): (&str, &str)) -> i32 {
    (key.chars().count() + label.chars().count() + 3) as i32
}

/// The buttons' row and spans: (y, kill, close).
pub fn buttons(cols: u16, rows: u16, processes: usize) -> (i32, Range<i32>, Range<i32>) {
    let (left, top, width, height) = area(cols, rows, processes);
    let total = button_width(KILL) + BUTTON_GAP + button_width(CLOSE);
    let start = left + 1 + ((width - 2 - total) / 2).max(0);
    let kill = start..start + button_width(KILL);
    let close_start = kill.end + BUTTON_GAP;
    (
        top + height - 2,
        kill,
        close_start..close_start + button_width(CLOSE),
    )
}

/// What a click at (x, y) means to the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Kill,
    Close,
    /// Inside the popup, not on a button.
    Inside,
    /// Outside the popup: closes it, like Esc.
    Outside,
}

pub fn click(cols: u16, rows: u16, processes: usize, x: i32, y: i32) -> Click {
    let (row, kill, close) = buttons(cols, rows, processes);
    if y == row && kill.contains(&x) {
        return Click::Kill;
    }
    if y == row && close.contains(&x) {
        return Click::Close;
    }
    let (left, top, width, height) = area(cols, rows, processes);
    if x >= left && x < left + width && y >= top && y < top + height {
        Click::Inside
    } else {
        Click::Outside
    }
}

/// Bytes as `ps`-style sizes: 512 KB, 300 MB, 4.2 GB.
pub fn bytes(n: u64) -> String {
    const KB: f64 = 1024.0;
    let n = n as f64;
    if n < KB * KB {
        format!("{:.0} KB", n / KB)
    } else if n < KB * KB * KB {
        format!("{:.0} MB", n / (KB * KB))
    } else {
        format!("{:.1} GB", n / (KB * KB * KB))
    }
}

/// When a process started, as `ps` shows it: the time if it started today
/// (`now`'s local day), else the day and month. `None` when unknown.
pub fn started(start: u64, now: u64) -> String {
    if start == 0 {
        return "?".into();
    }
    let (Some(then), Some(today)) = (local(start), local(now)) else {
        return "?".into();
    };
    if (then.tm_year, then.tm_yday) == (today.tm_year, today.tm_yday) {
        format!("{:02}:{:02}", then.tm_hour, then.tm_min)
    } else {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        format!(
            "{:02} {}",
            then.tm_mday,
            MONTHS[then.tm_mon.clamp(0, 11) as usize]
        )
    }
}

fn local(seconds: u64) -> Option<libc::tm> {
    let time = libc::time_t::try_from(seconds).ok()?;
    // SAFETY: `localtime_r` only writes to the `tm` passed in.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        (!libc::localtime_r(&time, &mut tm).is_null()).then_some(tm)
    }
}

/// One process row, `width` characters wide.
pub fn row(process: &ProcessSample, now: u64, width: usize) -> String {
    let command = if process.command_line.is_empty() {
        &process.command
    } else {
        &process.command_line
    };
    let cells = [
        process.pid.to_string(),
        if process.user.is_empty() {
            "?".into()
        } else {
            process.user.clone()
        },
        format!("{:.1}", process.cpu),
        bytes(process.memory_bytes),
        started(process.start_time, now),
    ];
    let mut line = String::new();
    for ((_, w), cell) in COLUMNS.iter().zip(cells) {
        line.push_str(&fit(&cell, *w));
    }
    line.push_str(command);
    fit(&line, width)
}

/// The column header row, `width` characters wide.
pub fn header(width: usize) -> String {
    let mut line: String = COLUMNS.iter().map(|(title, w)| fit(title, *w)).collect();
    line.push_str("Command");
    fit(&line, width)
}

/// `text` cut or padded to exactly `width` characters, keeping a space
/// between columns.
fn fit(text: &str, width: usize) -> String {
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    let pad = width.saturating_sub(out.chars().count());
    out.push_str(&" ".repeat(pad));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_fits_its_rows_and_the_screen() {
        assert_eq!(area(120, 40, 3), (10, 15, 100, 10));
        assert_eq!(visible_rows(120, 40, 3), 3);
        assert_eq!(area(80, 24, 50), (2, 1, 76, 22));
        assert_eq!(visible_rows(80, 24, 50), 15);
        assert_eq!(first_row(80, 24, 50), 5);
    }

    #[test]
    fn buttons_and_clicks() {
        // Inner width 98; buttons 8 + 4 + 11 = 23 wide.
        let (y, kill, close) = buttons(120, 40, 3);
        assert_eq!((y, kill.clone(), close.clone()), (23, 48..56, 60..71));
        assert_eq!(click(120, 40, 3, 50, 23), Click::Kill);
        assert_eq!(click(120, 40, 3, 65, 23), Click::Close);
        assert_eq!(click(120, 40, 3, 58, 23), Click::Inside);
        assert_eq!(click(120, 40, 3, 5, 5), Click::Outside);
    }

    #[test]
    fn sizes_and_start_times() {
        assert_eq!(bytes(512 * 1024), "512 KB");
        assert_eq!(bytes(300 * 1024 * 1024), "300 MB");
        assert_eq!(bytes(4_509_715_660), "4.2 GB");
        assert_eq!(started(0, 1_000_000), "?");
        // A minute before "now" is today, so it shows a time.
        let now = 1_765_000_000;
        assert_eq!(started(now - 60, now).len(), 5);
        assert!(started(now - 60, now).contains(':'));
        // Ten days earlier shows the day and month.
        assert_eq!(started(now - 10 * 86_400, now).len(), 6);
    }

    #[test]
    fn rows_are_laid_out_in_columns() {
        let process = ProcessSample {
            pid: 4242,
            command: "zsh".into(),
            cpu: 1.25,
            memory_bytes: 3 * 1024 * 1024,
            user: "alice".into(),
            start_time: 0,
            command_line: "-zsh --login".into(),
            ..ProcessSample::default()
        };
        let line = row(&process, 1_765_000_000, 60);
        assert_eq!(line.chars().count(), 60);
        assert!(
            line.starts_with("4242    alice       1.2    3 MB     ?        -zsh --login"),
            "{line:?}"
        );
        assert!(header(60).starts_with("PID     User        CPU %  Memory   Started  Command"));
    }
}

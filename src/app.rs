//! Application state and the main event loop.

use std::io;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::chart::{History, ZoomLevel};
use crate::cli::Cli;
use crate::sensors::{
    CPU_POLL_INTERVAL, CpuSensor, MEMORY_POLL_INTERVAL, MemorySensor, PROCESS_POLL_INTERVAL,
    ProcessGroup, ProcessSensor,
};
use crate::theme::Theme;
use crate::ui::{self, ScreenModel};

/// vtop refreshed the clock and load average once a second.
const HEADER_INTERVAL: Duration = Duration::from_secs(1);

pub struct App {
    theme: Theme,
    update_interval: Duration,
    quit_at: Option<Instant>,
    should_quit: bool,

    cpu: CpuSensor,
    memory: MemorySensor,
    processes: ProcessSensor,

    /// Draw ticks so far; each one records a Sample per chart.
    position: u64,
    cpu_history: History,
    memory_history: History,
    zoom: ZoomLevel,
    rows: Vec<[String; 4]>,
    selected: usize,
    scroll: usize,

    hostname: String,
    load_average: [f64; 3],
    clock: (u32, u32, u32),
}

/// When each periodic job runs next.
struct Timers {
    draw: Instant,
    cpu: Instant,
    memory: Instant,
    processes: Instant,
    header: Instant,
}

impl App {
    pub fn new(cli: &Cli, theme: Theme) -> Result<Self, sysinfo::Error> {
        let quit_at =
            (cli.quit_after > 0).then(|| Instant::now() + Duration::from_secs(cli.quit_after));
        let mut app = Self {
            theme,
            update_interval: Duration::from_millis(cli.update_interval),
            quit_at,
            should_quit: false,
            cpu: CpuSensor::new()?,
            memory: MemorySensor::new()?,
            processes: ProcessSensor::new()?,
            position: 0,
            cpu_history: History::default(),
            memory_history: History::default(),
            zoom: ZoomLevel::default(),
            rows: Vec::new(),
            selected: 0,
            scroll: 0,
            hostname: sysinfo::System::host_name().unwrap_or_default(),
            load_average: [0.0; 3],
            clock: (0, 0, 0),
        };
        // vtop polled every sensor once while setting up its charts.
        app.memory.poll();
        app.processes.poll();
        app.update_header();
        Ok(app)
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let start = Instant::now();
        let mut timers = Timers {
            draw: start + self.update_interval,
            cpu: start + CPU_POLL_INTERVAL,
            memory: start + MEMORY_POLL_INTERVAL,
            processes: start + PROCESS_POLL_INTERVAL,
            header: start + HEADER_INTERVAL,
        };
        terminal.draw(|frame| self.draw(frame))?;

        while !self.should_quit {
            let now = Instant::now();
            if self.quit_at.is_some_and(|t| now >= t) {
                break;
            }
            let mut redraw = false;
            if now >= timers.cpu {
                self.cpu.poll();
                timers.cpu = now + CPU_POLL_INTERVAL;
            }
            if now >= timers.memory {
                self.memory.poll();
                timers.memory = now + MEMORY_POLL_INTERVAL;
            }
            if now >= timers.processes {
                self.processes.poll();
                timers.processes = now + PROCESS_POLL_INTERVAL;
            }
            if now >= timers.header {
                self.update_header();
                timers.header = now + HEADER_INTERVAL;
                redraw = true;
            }
            if now >= timers.draw {
                self.tick();
                timers.draw = now + self.update_interval;
                redraw = true;
            }
            if redraw {
                terminal.draw(|frame| self.draw(frame))?;
            }

            let next = [
                timers.draw,
                timers.cpu,
                timers.memory,
                timers.processes,
                timers.header,
            ]
            .into_iter()
            .chain(self.quit_at)
            .min()
            .expect("there is always a timer");
            if event::poll(next.saturating_duration_since(Instant::now()))? {
                self.handle_event(event::read()?);
            }
        }
        Ok(())
    }

    /// vtop's `draw`: advance one position, record a Sample per chart and
    /// refresh the Process List.
    fn tick(&mut self) {
        self.position += 1;
        if let Some(sample) = self.cpu.sample() {
            self.cpu_history.record(self.position, sample);
        }
        if let Some(sample) = self.memory.sample() {
            self.memory_history.record(self.position, sample);
        }
        if let Some(groups) = self.processes.groups() {
            self.rows = groups.iter().map(table_row).collect();
        }
    }

    fn update_header(&mut self) {
        let load = sysinfo::System::load_average().unwrap_or_default();
        self.load_average = [load.one, load.five, load.fifteen];
        self.clock = local_time();
    }

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Press && is_quit_key(key) => {
                self.should_quit = true;
            }
            _ => {}
        }
    }

    fn draw(&self, frame: &mut Frame) {
        let area = frame.area();
        let model = ScreenModel {
            theme: &self.theme,
            hostname: &self.hostname,
            load_average: self.load_average,
            clock: self.clock,
            cpu: &self.cpu_history,
            memory: &self.memory_history,
            zoom: self.zoom,
            rows: &self.rows,
            selected: self.selected,
            scroll: self.scroll,
        };
        ui::render(&model, area.width, area.height).paint(frame.buffer_mut(), area);
    }
}

fn table_row(group: &ProcessGroup) -> [String; 4] {
    [
        group.command.clone(),
        group.cpu_percent.clone(),
        group.count.to_string(),
        group.memory_percent.clone(),
    ]
}

/// The local wall-clock time as (hours, minutes, seconds).
fn local_time() -> (u32, u32, u32) {
    // SAFETY: `time` and `localtime_r` only write to the values passed in.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return (0, 0, 0);
        }
        (tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32)
    }
}

/// `q`, `Esc` and `Ctrl+C` quit, as in vtop.
fn is_quit_key(key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => true,
        KeyCode::Char('c') => key.modifiers.contains(KeyModifiers::CONTROL),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_keys() {
        assert!(is_quit_key(KeyEvent::new(
            KeyCode::Char('q'),
            KeyModifiers::NONE
        )));
        assert!(is_quit_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
        assert!(is_quit_key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL
        )));
        assert!(!is_quit_key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::NONE
        )));
        assert!(!is_quit_key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE
        )));
    }

    #[test]
    fn local_time_is_a_valid_clock() {
        let (h, m, s) = local_time();
        assert!(h < 24 && m < 60 && s < 61);
    }
}

//! Application state and the main event loop.

use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::Frame;
use ratatui::crossterm::event;

use crate::cli::Cli;
use crate::dashboard::{Dashboard, Effect};
use crate::sensors::{
    CPU_POLL_INTERVAL, CpuSensor, MEMORY_POLL_INTERVAL, MemorySensor, PROCESS_POLL_INTERVAL,
    ProcessSensor,
};
use crate::ui;

/// vtop refreshed the clock and load average once a second.
const HEADER_INTERVAL: Duration = Duration::from_secs(1);

/// After `c` / `m`, vtop selected the first row 200 ms later.
const SORT_SELECT_DELAY: Duration = Duration::from_millis(200);

/// The terminal, the sensors and the clocks around a [`Dashboard`].
pub struct App {
    /// The theme to start with; the Dashboard owns the theme from then on.
    theme: String,
    /// Where the Theme Picker saves the theme it applies.
    config: Option<PathBuf>,
    update_interval: Duration,
    quit_at: Option<Instant>,
    should_quit: bool,

    cpu: CpuSensor,
    memory: MemorySensor,
    processes: ProcessSensor,

    dashboard: Dashboard,
    mouse: bool,
    select_first_at: Option<Instant>,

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
    pub fn new(cli: &Cli, theme: String, config: Option<PathBuf>) -> Result<Self, sysinfo::Error> {
        let quit_at =
            (cli.quit_after > 0).then(|| Instant::now() + Duration::from_secs(cli.quit_after));
        let mut app = Self {
            dashboard: Dashboard::new(&theme, cli.mouse, (0, 0)),
            theme,
            config,
            update_interval: Duration::from_millis(cli.update_interval),
            quit_at,
            should_quit: false,
            cpu: CpuSensor::new()?,
            memory: MemorySensor::new()?,
            processes: ProcessSensor::new()?,
            mouse: cli.mouse,
            select_first_at: None,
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
        let size = terminal.size()?;
        self.dashboard = Dashboard::new(&self.theme, self.mouse, (size.width, size.height));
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
            if self.select_first_at.is_some_and(|t| now >= t) {
                self.select_first_at = None;
                self.dashboard.select_first();
                redraw = true;
            }
            if now >= timers.draw {
                self.dashboard.tick(
                    self.cpu.sample(),
                    self.memory.sample(),
                    self.processes.groups(),
                );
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
            .chain(self.select_first_at)
            .min()
            .expect("there is always a timer");
            if event::poll(next.saturating_duration_since(Instant::now()))? {
                // Handle everything that is waiting, then redraw once.
                loop {
                    let effects = self.dashboard.handle_event(event::read()?);
                    for effect in effects {
                        self.perform(effect);
                    }
                    if self.should_quit || !event::poll(Duration::ZERO)? {
                        break;
                    }
                }
                if !self.should_quit {
                    terminal.draw(|frame| self.draw(frame))?;
                }
            }
        }
        Ok(())
    }

    fn perform(&mut self, effect: Effect) {
        match effect {
            Effect::Quit => self.should_quit = true,
            Effect::Kill(group) => group.terminate(),
            Effect::SaveTheme(name) => {
                // The theme stays applied for this session even if saving
                // fails, e.g. on a read-only home directory.
                if let Some(path) = &self.config {
                    let _ = crate::config::save_theme(path, &name);
                }
            }
            Effect::Sort(sort) => {
                if self.processes.sort() != sort {
                    self.processes.set_sort(sort);
                    self.processes.poll();
                    self.select_first_at = Some(Instant::now() + SORT_SELECT_DELAY);
                }
            }
        }
    }

    fn update_header(&mut self) {
        let load = sysinfo::System::load_average().unwrap_or_default();
        self.load_average = [load.one, load.five, load.fifteen];
        self.clock = local_time();
    }

    fn draw(&self, frame: &mut Frame) {
        let area = frame.area();
        let model = self
            .dashboard
            .model(&self.hostname, self.load_average, self.clock);
        ui::render(&model, area.width, area.height).paint(frame.buffer_mut(), area);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_time_is_a_valid_clock() {
        let (h, m, s) = local_time();
        assert!(h < 24 && m < 60 && s < 61);
    }
}

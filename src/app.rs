//! Application state and the main event loop.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyModifiers};

use crate::cli::Cli;
use crate::dashboard::{Dashboard, Effect};
use crate::notice::{self, Notice};
use crate::sensors::{
    CPU_POLL_INTERVAL, CpuSensor, MEMORY_POLL_INTERVAL, MachineSensor, MemorySensor,
    OVERVIEW_POLL_INTERVAL, PROCESS_POLL_INTERVAL, ProcessSensor,
};
use crate::ui;
use crate::update::{self, InstallMethod, State};

/// vtop refreshed the clock and load average once a second.
const HEADER_INTERVAL: Duration = Duration::from_secs(1);

/// After `c` / `m`, vtop selected the first row 200 ms later.
const SORT_SELECT_DELAY: Duration = Duration::from_millis(200);

/// How the screen was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// `q` or Esc.
    Quit,
    /// Ctrl+C or `--quit-after`: leave without asking anything.
    Silent,
    /// `!` or a click on the Update Notice.
    Update,
}

/// What the App knows about updates when it starts.
pub struct Updates {
    pub method: InstallMethod,
    /// What earlier runs learned.
    pub state: State,
    /// The running Update Check, if one was due.
    pub check: Option<Receiver<String>>,
}

impl Updates {
    /// The Notice for `latest`, if it is newer than this version.
    fn notice(&self, latest: &str) -> Option<Notice> {
        update::is_newer(latest, update::CURRENT).then(|| Notice {
            version: latest.to_owned(),
            can_update: self.method.can_update(),
            skipped: self.state.is_skipped(latest),
        })
    }
}

/// The terminal, the sensors and the clocks around a [`Dashboard`].
pub struct App {
    /// The theme to start with; the Dashboard owns the theme from then on.
    theme: String,
    /// Where the Theme Picker saves the theme it applies.
    config: Option<PathBuf>,
    update_interval: Duration,
    quit_at: Option<Instant>,
    exit: Option<Exit>,
    /// `None` when update checks are turned off.
    updates: Option<Updates>,
    /// When the Update Notice appeared.
    notice_since: Instant,

    cpu: CpuSensor,
    memory: MemorySensor,
    processes: ProcessSensor,
    /// `None` when the Overview is turned off.
    machine: Option<MachineSensor>,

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
    overview: Instant,
    header: Instant,
}

impl App {
    pub fn new(
        cli: &Cli,
        theme: String,
        config: Option<PathBuf>,
        updates: Option<Updates>,
        overview: bool,
    ) -> Result<Self, sysinfo::Error> {
        let quit_at =
            (cli.quit_after > 0).then(|| Instant::now() + Duration::from_secs(cli.quit_after));
        let mut app = Self {
            dashboard: Dashboard::new(&theme, cli.mouse, (0, 0)),
            theme,
            config,
            update_interval: Duration::from_millis(cli.update_interval),
            quit_at,
            exit: None,
            updates,
            notice_since: Instant::now(),
            cpu: CpuSensor::new()?,
            memory: MemorySensor::new()?,
            processes: ProcessSensor::new()?,
            machine: if overview {
                Some(MachineSensor::new()?)
            } else {
                None
            },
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

    /// Runs until the user leaves. Also returns the Update Notice, if there
    /// was one, for what happens after the screen closes.
    pub fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<(Exit, Option<Notice>)> {
        let start = Instant::now();
        let mut timers = Timers {
            draw: start + self.update_interval,
            cpu: start + CPU_POLL_INTERVAL,
            memory: start + MEMORY_POLL_INTERVAL,
            processes: start + PROCESS_POLL_INTERVAL,
            overview: start + OVERVIEW_POLL_INTERVAL,
            header: start + HEADER_INTERVAL,
        };
        let size = terminal.size()?;
        let zoom = |key| {
            self.config
                .as_deref()
                .map(|path| crate::config::zoom(path, key))
                .unwrap_or_default()
        };
        let dashboard = Dashboard::new(&self.theme, self.mouse, (size.width, size.height))
            .with_zoom(
                zoom(crate::config::CPU_ZOOM),
                zoom(crate::config::MEMORY_ZOOM),
            );
        self.dashboard = match &self.machine {
            Some(sensor) => {
                let mut dashboard = dashboard.with_overview();
                dashboard.set_machine(sensor.machine().clone());
                dashboard
            }
            None => dashboard,
        };
        // A newer Release found by an earlier run shows at once.
        let known = self
            .updates
            .as_ref()
            .and_then(|u| u.state.available(update::CURRENT))
            .map(str::to_owned);
        if let Some(latest) = known {
            self.show_notice(&latest);
        }
        let mut animate_at = start;
        terminal.draw(|frame| self.draw(frame))?;

        while self.exit.is_none() {
            let now = Instant::now();
            if self.quit_at.is_some_and(|t| now >= t) {
                break;
            }
            let mut redraw = false;
            if let Some(latest) = self.check_result() {
                self.show_notice(&latest);
                redraw = true;
            }
            let shimmering = self.dashboard.notice().is_some_and(|n| !n.skipped);
            if shimmering && now >= animate_at {
                let ms = now.duration_since(self.notice_since).as_millis() as u64;
                self.dashboard.animate(ms);
                animate_at = now + Duration::from_millis(notice::next_frame_in(ms));
                redraw = true;
            }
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
            if now >= timers.overview {
                if let Some(sensor) = self.machine.as_mut() {
                    sensor.poll();
                    self.dashboard.set_machine(sensor.machine().clone());
                    redraw = true;
                }
                timers.overview = now + OVERVIEW_POLL_INTERVAL;
            }
            if now >= timers.header {
                self.update_header();
                if self.machine.is_some() {
                    self.dashboard.set_uptime(MachineSensor::uptime());
                }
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
                timers.overview,
                timers.header,
            ]
            .into_iter()
            .chain(self.quit_at)
            .chain(self.select_first_at)
            .chain(shimmering.then_some(animate_at))
            .min()
            .expect("there is always a timer");
            if event::poll(next.saturating_duration_since(Instant::now()))? {
                // Handle everything that is waiting, then redraw once.
                loop {
                    let event = event::read()?;
                    let interrupt = is_ctrl_c(&event);
                    let effects = self.dashboard.handle_event(event);
                    for effect in effects {
                        self.perform(effect);
                    }
                    if interrupt && self.exit == Some(Exit::Quit) {
                        self.exit = Some(Exit::Silent);
                    }
                    if self.exit.is_some() || !event::poll(Duration::ZERO)? {
                        break;
                    }
                }
                if self.exit.is_none() {
                    terminal.draw(|frame| self.draw(frame))?;
                }
            }
        }
        // A check that finished just now still counts.
        if let Some(latest) = self.check_result() {
            self.show_notice(&latest);
        }
        let notice = self.dashboard.notice().cloned();
        Ok((self.exit.unwrap_or(Exit::Silent), notice))
    }

    fn check_result(&self) -> Option<String> {
        self.updates.as_ref()?.check.as_ref()?.try_recv().ok()
    }

    fn show_notice(&mut self, latest: &str) {
        if let Some(notice) = self.updates.as_ref().and_then(|u| u.notice(latest))
            && self.dashboard.notice() != Some(&notice)
        {
            self.notice_since = Instant::now();
            self.dashboard.set_notice(notice);
        }
    }

    fn perform(&mut self, effect: Effect) {
        match effect {
            Effect::Quit => self.exit = Some(Exit::Quit),
            Effect::Update => self.exit = Some(Exit::Update),
            Effect::OpenReleasePage => update::open_release_page(),
            Effect::Kill(group) => group.terminate(),
            Effect::SaveZoom(panel, zoom) => {
                let key = if panel == crate::ui::Panel::Cpu {
                    crate::config::CPU_ZOOM
                } else {
                    crate::config::MEMORY_ZOOM
                };
                // Like the theme, the Zoom Level stays even if saving fails.
                if let Some(path) = &self.config {
                    let _ = crate::config::save_zoom(path, key, zoom);
                }
            }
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

fn is_ctrl_c(event: &Event) -> bool {
    matches!(event, Event::Key(key)
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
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

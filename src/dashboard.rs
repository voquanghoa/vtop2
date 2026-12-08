//! What vtop2 shows and how input changes it, without a terminal, sensors or
//! clocks: the App feeds it Samples, Process Groups and events, and performs
//! the Effects it returns. Tests drive it the same way, side by side with
//! vtop itself (tools/reference/screen.js).

use ratatui::crossterm::event::Event;

use crate::chart::{History, ZoomLevel};
use crate::input::{Action, Input};
use crate::list::ListState;
use crate::sensors::{ProcessGroup, SortOrder};
use crate::theme::Theme;
use crate::ui::{Layout, ScreenModel};

/// Work only the App can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Quit,
    /// Kill Group on this Process Group.
    Kill(ProcessGroup),
    /// Switch the Sort Order, re-poll, and call `select_first` 200 ms later
    /// (only when the Sort Order actually changes, as in vtop).
    Sort(SortOrder),
}

#[derive(Debug, Default)]
pub struct Dashboard {
    /// Draw ticks so far; each one records a Sample per chart.
    position: u64,
    cpu_history: History,
    memory_history: History,
    zoom: ZoomLevel,
    /// The Process Groups shown, in Process List order.
    groups: Vec<ProcessGroup>,
    rows: Vec<[String; 4]>,
    list: ListState,
    /// Whether the selection follows its Process Group across refreshes.
    /// It does once the user has chosen a row; until then, and again after a
    /// Sort Order change, it stays on its row like vtop's
    /// (docs/adr/0005-selection-follows-process-group.md).
    hold_selection: bool,
    input: Input,
    mouse: bool,
    /// The screen size, for the Process List's height.
    size: (u16, u16),
}

impl Dashboard {
    pub fn new(mouse: bool, size: (u16, u16)) -> Self {
        Self {
            mouse,
            size,
            ..Self::default()
        }
    }

    /// vtop's `draw`: advance one position, record a Sample per chart and
    /// replace the Process List's items (blessed `setItems`). `groups` is
    /// `None` until the process sensor has a reading.
    pub fn tick(&mut self, cpu: Option<u8>, memory: Option<u8>, groups: Option<&[ProcessGroup]>) {
        self.position += 1;
        if let Some(sample) = cpu {
            self.cpu_history.record(self.position, sample);
        }
        if let Some(sample) = memory {
            self.memory_history.record(self.position, sample);
        }
        let selected = self
            .groups
            .get(self.list.selected())
            .filter(|_| self.hold_selection)
            .map(|g| g.command.clone());
        if let Some(groups) = groups {
            self.groups = groups.to_vec();
        }
        self.rows = self.groups.iter().map(table_row).collect();
        let keep = selected.and_then(|name| self.groups.iter().position(|g| g.command == name));
        self.list
            .set_items(self.groups.len(), keep, self.visible_rows());
    }

    /// After a Sort Order change: select the first row, as vtop did 200 ms
    /// after `c` / `m`.
    pub fn select_first(&mut self) {
        self.hold_selection = false;
        self.list.select(0, self.visible_rows());
    }

    pub fn handle_event(&mut self, event: Event) -> Vec<Effect> {
        let actions = match event {
            Event::Key(key) if key.kind == ratatui::crossterm::event::KeyEventKind::Press => {
                self.input.key(key)
            }
            Event::Mouse(mouse) if self.mouse => {
                let layout = Layout::new(self.size.0, self.size.1);
                self.input
                    .mouse(mouse, layout.list_area(), self.list.base())
            }
            Event::Resize(width, height) => {
                self.size = (width, height);
                // vtop rebuilt its list on resize, losing the selection, and
                // left the Footer and load average where they were. vtop2
                // keeps the selection in view and lays everything out again.
                self.list.resize(self.visible_rows());
                Vec::new()
            }
            _ => Vec::new(),
        };
        actions
            .into_iter()
            .filter_map(|action| self.perform(action))
            .collect()
    }

    fn perform(&mut self, action: Action) -> Option<Effect> {
        match action {
            Action::Quit => return Some(Effect::Quit),
            Action::HoldSelection => self.hold_selection = true,
            Action::KillGroup => {
                return self
                    .groups
                    .get(self.list.selected())
                    .cloned()
                    .map(Effect::Kill);
            }
            Action::Sort(sort) => return Some(Effect::Sort(sort)),
            Action::ZoomIn => self.zoom.zoom_in(),
            Action::ZoomOut => self.zoom.zoom_out(),
            Action::List(command) => {
                self.hold_selection = true;
                self.list.apply(command, self.visible_rows());
            }
        }
        None
    }

    /// Everything on screen, for `ui::render`.
    pub fn model<'a>(
        &'a self,
        theme: &'a Theme,
        hostname: &'a str,
        load_average: [f64; 3],
        clock: (u32, u32, u32),
    ) -> ScreenModel<'a> {
        ScreenModel {
            theme,
            hostname,
            load_average,
            clock,
            cpu: &self.cpu_history,
            memory: &self.memory_history,
            zoom: self.zoom,
            rows: &self.rows,
            selected: self.list.selected(),
            scroll: self.list.base(),
        }
    }

    /// Rows the Process List shows at the current screen size.
    fn visible_rows(&self) -> i64 {
        Layout::new(self.size.0, self.size.1).list_height() as i64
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

/// Compares every cell with vtop's own app.js rendered by blessed, including
/// scenarios that press keys, use the mouse and resize the terminal. Generated
/// by `tools/reference/screen.js` into `tests/fixtures/screen.json`.
#[cfg(test)]
mod reference_tests {
    use super::*;
    use crate::blessed::Attr;
    use crate::ui::render;
    use ratatui::crossterm::event::{
        KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    };
    use serde_json::Value;

    const FIXTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/screen.json"
    ));

    fn decode(attr: u32) -> String {
        let colour = |c: u32| {
            if c == 0x1ff {
                "-".to_owned()
            } else {
                c.to_string()
            }
        };
        format!(
            "{}f{}/b{}",
            if attr >> 18 & 1 == 1 { "B" } else { "" },
            colour(attr >> 9 & 0x1ff),
            colour(attr & 0x1ff)
        )
    }

    fn groups(rows: &Value) -> Vec<ProcessGroup> {
        let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        rows.as_array()
            .unwrap()
            .iter()
            .map(|p| ProcessGroup {
                command: text(&p[0]),
                cpu_percent: text(&p[1]),
                count: p[2].as_u64().unwrap() as usize,
                memory_percent: text(&p[3]),
                pids: Vec::new(),
                cpu: 0.0,
                memory: 0.0,
            })
            .collect()
    }

    /// A key as the fixtures spell it.
    fn key(name: &str) -> KeyEvent {
        let (code, modifiers) = match name {
            "up" => (KeyCode::Up, KeyModifiers::NONE),
            "down" => (KeyCode::Down, KeyModifiers::NONE),
            "left" => (KeyCode::Left, KeyModifiers::NONE),
            "right" => (KeyCode::Right, KeyModifiers::NONE),
            ctrl if ctrl.starts_with("C-") => (
                KeyCode::Char(ctrl.chars().nth(2).unwrap()),
                KeyModifiers::CONTROL,
            ),
            c => {
                let c = c.chars().next().unwrap();
                let shift = if c.is_ascii_uppercase() {
                    KeyModifiers::SHIFT
                } else {
                    KeyModifiers::NONE
                };
                (KeyCode::Char(c), shift)
            }
        };
        KeyEvent::new(code, modifiers)
    }

    fn mouse(step: &Value) -> MouseEvent {
        let kind = match step["kind"].as_str().unwrap() {
            "wheeldown" => MouseEventKind::ScrollDown,
            "wheelup" => MouseEventKind::ScrollUp,
            "click" => MouseEventKind::Up(MouseButton::Left),
            other => panic!("unknown mouse step {other}"),
        };
        MouseEvent {
            kind,
            column: step["x"].as_u64().unwrap() as u16,
            row: step["y"].as_u64().unwrap() as u16,
            modifiers: KeyModifiers::NONE,
        }
    }

    /// Compares one rendered screen with one snapshot of vtop's.
    fn compare(
        screen: &crate::blessed::Screen,
        snapshot: &Value,
        label: &str,
        failures: &mut Vec<String>,
    ) {
        let (cols, rows) = (
            snapshot["cols"].as_u64().unwrap() as usize,
            snapshot["rows"].as_u64().unwrap() as usize,
        );
        for y in 0..rows {
            let expected_text = snapshot["text"][y].as_str().unwrap();
            let mut expected_attrs = Vec::new();
            for run in snapshot["attrs"][y].as_array().unwrap() {
                let (attr, n) = (
                    run[0].as_u64().unwrap() as u32,
                    run[1].as_u64().unwrap() as usize,
                );
                expected_attrs.extend(std::iter::repeat_n(attr, n));
            }
            let actual: Vec<(Attr, char)> = (0..cols as i32)
                .map(|x| screen.get(x, y as i32).unwrap())
                .collect();
            let actual_text: String = actual.iter().map(|(_, c)| c).collect();
            if actual_text != expected_text {
                failures.push(format!(
                    "{label} row {y} text\n  vtop:  {expected_text:?}\n  vtop2: {actual_text:?}"
                ));
                continue;
            }
            if let Some(x) = (0..cols).find(|&x| actual[x].0.packed() != expected_attrs[x]) {
                failures.push(format!(
                    "{label} row {y} col {x} ({:?}): vtop {} vs vtop2 {}",
                    actual[x].1,
                    decode(expected_attrs[x]),
                    decode(actual[x].0.packed())
                ));
            }
        }
    }

    /// Runs one fixture's draw ticks and steps as screen.js ran vtop, and
    /// compares every snapshot.
    fn check(fixture: &Value, failures: &mut Vec<String>) {
        let name = fixture["name"].as_str().unwrap();
        let theme = Theme::by_name(fixture["theme"].as_str().unwrap()).unwrap();
        let load: Vec<f64> = fixture["loadAverage"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let clock: Vec<u32> = fixture["clock"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap() as u32)
            .collect();
        let mut size = (
            fixture["cols"].as_u64().unwrap() as u16,
            fixture["rows"].as_u64().unwrap() as u16,
        );
        let by_cpu = groups(&fixture["processes"]);
        let by_memory = groups(&fixture["byMemory"]);
        let mut sort = SortOrder::Cpu;
        let mut dashboard = Dashboard::new(true, size);
        let sample = |key: &str, tick: usize| fixture[key][tick - 1].as_u64().map(|v| v as u8);
        let steps = fixture["steps"].as_array().unwrap();
        let snapshots = fixture["snapshots"].as_array().unwrap();
        for tick in 1..=fixture["ticks"].as_u64().unwrap() as usize {
            let shown = match sort {
                SortOrder::Cpu => &by_cpu,
                SortOrder::Memory => &by_memory,
            };
            dashboard.tick(sample("cpu", tick), sample("memory", tick), Some(shown));
            if let Some(snapshot) = snapshots.iter().find(|s| s["tick"] == tick) {
                let model = dashboard.model(
                    &theme,
                    fixture["hostname"].as_str().unwrap(),
                    [load[0], load[1], load[2]],
                    (clock[0], clock[1], clock[2]),
                );
                let expected = (snapshot["cols"].as_u64(), snapshot["rows"].as_u64());
                assert_eq!(
                    expected,
                    (Some(size.0 as u64), Some(size.1 as u64)),
                    "{name}"
                );
                let screen = render(&model, size.0, size.1);
                compare(&screen, snapshot, &format!("{name} @tick {tick}"), failures);
            }
            let mut select_first = false;
            for step in steps.iter().filter(|s| s["tick"] == tick) {
                let mut events = Vec::new();
                for name in step["keys"].as_array().into_iter().flatten() {
                    events.push(Event::Key(key(name.as_str().unwrap())));
                }
                if !step["mouse"].is_null() {
                    events.push(Event::Mouse(mouse(&step["mouse"])));
                }
                if let Some(resize) = step["resize"].as_array() {
                    size = (
                        resize[0].as_u64().unwrap() as u16,
                        resize[1].as_u64().unwrap() as u16,
                    );
                    events.push(Event::Resize(size.0, size.1));
                }
                for event in events {
                    for effect in dashboard.handle_event(event) {
                        match effect {
                            Effect::Sort(order) if order != sort => {
                                sort = order;
                                select_first = true;
                            }
                            Effect::Sort(_) => {}
                            other => panic!("unexpected {other:?}"),
                        }
                    }
                }
            }
            // vtop's 200 ms timer fires before the next 300 ms draw tick.
            if select_first {
                dashboard.select_first();
            }
        }
    }

    #[test]
    fn matches_vtop_screens() {
        let fixtures: Vec<Value> = serde_json::from_str(FIXTURES).unwrap();
        assert!(
            fixtures
                .iter()
                .any(|f| !f["steps"].as_array().unwrap().is_empty())
        );
        let mut failures = Vec::new();
        for fixture in &fixtures {
            check(fixture, &mut failures);
        }
        assert!(
            failures.is_empty(),
            "{} mismatches:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}

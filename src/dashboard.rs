//! What vtop2 shows and how input changes it, without a terminal, sensors or
//! clocks: the App feeds it Samples, Process Groups and events, and performs
//! the Effects it returns. Tests drive it the same way, side by side with
//! vtop itself (tools/reference/screen.js).

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};

use crate::chart::{History, ZoomLevel};
use crate::input::{Action, Input, ListCommand};
use crate::list::ListState;
use crate::picker::{self, ThemePicker};
use crate::sensors::{ProcessGroup, SortOrder};
use crate::theme::{self, Theme};
use crate::ui::{Layout, PickerView, ScreenModel};

/// Work only the App can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Quit,
    /// Kill Group on this Process Group.
    Kill(ProcessGroup),
    /// Save this theme as the one to start with (the Theme Picker's Apply).
    SaveTheme(String),
    /// Switch the Sort Order, re-poll, and call `select_first` 200 ms later
    /// (only when the Sort Order actually changes, as in vtop).
    Sort(SortOrder),
}

#[derive(Debug)]
pub struct Dashboard {
    /// The theme on screen: the one in use, or the one being previewed.
    theme: Theme,
    /// Index into `theme::names()` of `theme`.
    theme_index: usize,
    /// The Theme Picker, while it is open.
    picker: Option<ThemePicker>,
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
    /// `theme` is a bundled theme's name, already checked by the CLI.
    pub fn new(theme: &str, mouse: bool, size: (u16, u16)) -> Self {
        let theme_index = theme::names()
            .iter()
            .position(|name| *name == theme)
            .expect("the CLI only accepts bundled themes");
        Self {
            theme: Self::load(theme_index),
            theme_index,
            picker: None,
            position: 0,
            cpu_history: History::default(),
            memory_history: History::default(),
            zoom: ZoomLevel::default(),
            groups: Vec::new(),
            rows: Vec::new(),
            list: ListState::default(),
            hold_selection: false,
            input: Input::default(),
            mouse,
            size,
        }
    }

    fn load(index: usize) -> Theme {
        Theme::by_name(theme::names()[index]).expect("bundled themes load")
    }

    /// Shows theme `index` on the whole screen.
    fn show_theme(&mut self, index: usize) {
        self.theme_index = index;
        self.theme = Self::load(index);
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
        if self.picker.is_some() {
            return self.picker_event(event);
        }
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

    /// While the Theme Picker is open it takes every key and click: nothing
    /// reaches the Process List, so `dd` cannot fire by accident.
    fn picker_event(&mut self, event: Event) -> Vec<Effect> {
        let (cols, rows) = self.size;
        let visible = picker::visible_rows(cols, rows);
        let Some(picker) = self.picker.as_mut() else {
            return Vec::new();
        };
        let command = match event {
            Event::Key(KeyEvent {
                code,
                modifiers,
                kind: KeyEventKind::Press,
                ..
            }) => match code {
                KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => {
                    return vec![Effect::Quit];
                }
                KeyCode::Up | KeyCode::Char('k') => ListCommand::Move(-1),
                KeyCode::Down | KeyCode::Char('j') => ListCommand::Move(1),
                KeyCode::Home | KeyCode::Char('g') => ListCommand::First,
                KeyCode::End | KeyCode::Char('G') => ListCommand::Last,
                KeyCode::Enter => return self.close_picker(true),
                KeyCode::Esc => return self.close_picker(false),
                _ => return Vec::new(),
            },
            Event::Mouse(mouse) if self.mouse => {
                let (x, y) = (i32::from(mouse.column), i32::from(mouse.row));
                match mouse.kind {
                    MouseEventKind::ScrollDown => ListCommand::Move(1),
                    MouseEventKind::ScrollUp => ListCommand::Move(-1),
                    MouseEventKind::Up(MouseButton::Left) => {
                        match picker::click(cols, rows, x, y) {
                            picker::Click::Row(row) => {
                                ListCommand::Select(picker.scroll() as i64 + row)
                            }
                            picker::Click::Apply => return self.close_picker(true),
                            picker::Click::Cancel => return self.close_picker(false),
                            picker::Click::None => return Vec::new(),
                        }
                    }
                    _ => return Vec::new(),
                }
            }
            Event::Resize(width, height) => {
                self.size = (width, height);
                picker.resize(picker::visible_rows(width, height));
                self.list.resize(self.visible_rows());
                return Vec::new();
            }
            _ => return Vec::new(),
        };
        picker.apply(command, visible);
        let selected = picker.selected();
        self.show_theme(selected);
        Vec::new()
    }

    /// Enter / Apply keeps the previewed theme; Esc / Cancel restores the
    /// one in use before.
    fn close_picker(&mut self, keep: bool) -> Vec<Effect> {
        let Some(picker) = self.picker.take() else {
            return Vec::new();
        };
        if keep {
            vec![Effect::SaveTheme(
                theme::names()[self.theme_index].to_owned(),
            )]
        } else {
            self.show_theme(picker.original());
            Vec::new()
        }
    }

    fn perform(&mut self, action: Action) -> Option<Effect> {
        match action {
            Action::OpenThemePicker => {
                let visible = picker::visible_rows(self.size.0, self.size.1);
                self.picker = Some(ThemePicker::open(self.theme_index, visible));
            }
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
        hostname: &'a str,
        load_average: [f64; 3],
        clock: (u32, u32, u32),
    ) -> ScreenModel<'a> {
        ScreenModel {
            theme: &self.theme,
            picker: self.picker.as_ref().map(|p| PickerView {
                selected: p.selected(),
                scroll: p.scroll(),
            }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::TermColour;
    use crate::ui::render;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};

    fn press(dashboard: &mut Dashboard, code: KeyCode) -> Vec<Effect> {
        dashboard.handle_event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
    }

    fn group(command: &str) -> ProcessGroup {
        ProcessGroup {
            command: command.into(),
            cpu_percent: "0.0".into(),
            count: 1,
            memory_percent: "0.0".into(),
            pids: vec![u32::MAX],
            cpu: 0.0,
            memory: 0.0,
        }
    }

    fn screen_text(dashboard: &Dashboard, cols: u16, rows: u16) -> Vec<String> {
        let screen = render(&dashboard.model("host", [0.0; 3], (0, 0, 0)), cols, rows);
        (0..rows as i32)
            .map(|y| {
                (0..cols as i32)
                    .map(|x| screen.get(x, y).unwrap().1)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn picker_previews_while_moving_and_enter_keeps_the_theme() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        press(&mut dashboard, KeyCode::Char('t'));
        assert!(dashboard.picker.is_some());
        press(&mut dashboard, KeyCode::Down); // seti
        assert_eq!(dashboard.theme, Theme::by_name("seti").unwrap());
        press(&mut dashboard, KeyCode::Char('j')); // wizard
        press(&mut dashboard, KeyCode::Down); // stays on the last theme
        assert_eq!(dashboard.theme, Theme::by_name("wizard").unwrap());
        assert_eq!(
            press(&mut dashboard, KeyCode::Enter),
            vec![Effect::SaveTheme("wizard".into())]
        );
        assert!(dashboard.picker.is_none());
        assert_eq!(dashboard.theme, Theme::by_name("wizard").unwrap());
        // Reopening starts on the theme now in use.
        press(&mut dashboard, KeyCode::Char('t'));
        assert_eq!(dashboard.picker.as_ref().unwrap().selected(), 11);
    }

    #[test]
    fn esc_restores_the_theme_and_does_not_quit() {
        let mut dashboard = Dashboard::new("nord", true, (80, 24));
        press(&mut dashboard, KeyCode::Char('t'));
        press(&mut dashboard, KeyCode::Char('g')); // acid
        assert_eq!(dashboard.theme, Theme::by_name("acid").unwrap());
        assert_eq!(press(&mut dashboard, KeyCode::Esc), vec![]);
        assert!(dashboard.picker.is_none());
        assert_eq!(dashboard.theme, Theme::by_name("nord").unwrap());
        // Closed again, Esc quits as in vtop.
        assert_eq!(press(&mut dashboard, KeyCode::Esc), vec![Effect::Quit]);
    }

    #[test]
    fn keys_do_not_reach_the_process_list_while_the_picker_is_open() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        dashboard.tick(None, None, Some(&[group("a"), group("b"), group("c")]));
        press(&mut dashboard, KeyCode::Char('t'));
        for code in [
            KeyCode::Char('d'),
            KeyCode::Char('d'),
            KeyCode::Char('q'),
            KeyCode::Char('m'),
        ] {
            assert_eq!(press(&mut dashboard, code), vec![]);
        }
        press(&mut dashboard, KeyCode::Char('j'));
        press(&mut dashboard, KeyCode::Esc);
        assert_eq!(dashboard.list.selected(), 0);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        press(&mut dashboard, KeyCode::Char('t'));
        assert_eq!(
            dashboard.handle_event(Event::Key(ctrl_c)),
            vec![Effect::Quit]
        );
    }

    #[test]
    fn popup_lists_every_theme_and_the_buttons() {
        let mut dashboard = Dashboard::new("gruvbox", true, (80, 24));
        press(&mut dashboard, KeyCode::Char('t'));
        let text = screen_text(&dashboard, 80, 24);
        let cells =
            |y: usize, x: usize, n: usize| text[y].chars().skip(x).take(n).collect::<String>();
        assert_eq!(cells(4, 24, 32), format!("┌─ Theme {}┐", "─".repeat(22)));
        assert_eq!(cells(5, 25, 30), format!(" acid{}", " ".repeat(25)));
        assert_eq!(cells(16, 25, 30), format!(" wizard{}", " ".repeat(23)));
        assert_eq!(cells(17, 25, 30), " ".repeat(30));
        assert_eq!(cells(18, 24, 32), "│  Enter  Apply    Esc  Cancel │");
        assert_eq!(cells(19, 24, 32), format!("└{}┘", "─".repeat(30)));
        let screen = render(&dashboard.model("host", [0.0; 3], (0, 0, 0)), 80, 24);
        let theme = Theme::by_name("gruvbox").unwrap();
        // gruvbox (the 7th theme) is highlighted in gruvbox's colours.
        assert_eq!(screen.get(26, 11).unwrap().0.bg, theme.selected_bg);
        assert_eq!(screen.get(26, 10).unwrap().0.bg, theme.item_bg);
        // The key chips are black on white, like the Footer's.
        let chip = screen.get(27, 18).unwrap();
        assert_eq!(
            (chip.1, chip.0.fg, chip.0.bg),
            ('E', TermColour::Indexed(0), TermColour::Indexed(7))
        );
    }

    #[test]
    fn small_terminal_scrolls_the_picker() {
        let mut dashboard = Dashboard::new("wizard", true, (40, 8));
        press(&mut dashboard, KeyCode::Char('t'));
        let picker = dashboard.picker.as_ref().unwrap();
        assert_eq!((picker.selected(), picker.scroll()), (11, 10)); // 2 rows visible
        dashboard.handle_event(Event::Resize(80, 24));
        press(&mut dashboard, KeyCode::Up);
        let text = screen_text(&dashboard, 80, 24);
        assert!(text[15].contains(" seti "), "{}", text[15]);
    }

    #[test]
    fn mouse_picks_a_theme_and_presses_the_buttons() {
        let click = |dashboard: &mut Dashboard, column, row| {
            dashboard.handle_event(Event::Mouse(MouseEvent {
                kind: MouseEventKind::Up(MouseButton::Left),
                column,
                row,
                modifiers: KeyModifiers::NONE,
            }))
        };
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        press(&mut dashboard, KeyCode::Char('t'));
        click(&mut dashboard, 30, 6); // becca
        assert_eq!(dashboard.theme, Theme::by_name("becca").unwrap());
        assert_eq!(click(&mut dashboard, 50, 18), vec![]); // Cancel saves nothing
        assert!(dashboard.picker.is_none());
        assert_eq!(dashboard.theme, Theme::by_name("parallax").unwrap());
        press(&mut dashboard, KeyCode::Char('t'));
        click(&mut dashboard, 30, 13); // nord
        assert_eq!(
            click(&mut dashboard, 28, 18),
            vec![Effect::SaveTheme("nord".into())]
        );
        assert!(dashboard.picker.is_none());
        assert_eq!(dashboard.theme, Theme::by_name("nord").unwrap());
        // With --no-mouse, clicks do nothing.
        let mut dashboard = Dashboard::new("parallax", false, (80, 24));
        press(&mut dashboard, KeyCode::Char('t'));
        click(&mut dashboard, 30, 6);
        assert_eq!(dashboard.theme, Theme::by_name("parallax").unwrap());
    }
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
        let mut dashboard = Dashboard::new(fixture["theme"].as_str().unwrap(), true, size);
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

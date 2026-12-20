//! What vtop2 shows and how input changes it, without a terminal, sensors or
//! clocks: the App feeds it Samples, Process Groups and events, and performs
//! the Effects it returns. Tests drive it the same way, side by side with
//! vtop itself (tools/reference/screen.js).

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};

use crate::chart::{History, ZoomLevel};
use crate::details;
use crate::fuzzy;
use crate::input::{Action, Input, ListCommand};
use crate::list::ListState;
use crate::notice::Notice;
use crate::picker::{self, ThemePicker};
use crate::sensors::{Machine, ProcessGroup, SortOrder, sort_groups};
use crate::theme::{self, Theme};
use crate::ui::{
    self, DetailsView, Direction, Layout, OverviewView, Panel, PickerView, ScreenModel, SearchView,
    View,
};

/// Work only the App can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Quit,
    /// Kill Group on this Process Group.
    Kill(ProcessGroup),
    /// Save this theme as the one to start with (the Theme Picker's Apply).
    SaveTheme(String),
    /// Switch the sensor's Sort Order, re-poll, and call `select_first`
    /// 200 ms later, as vtop did. Only sent when the Sort Order changes.
    Sort(SortOrder),
    /// Close the screen, run the Update and start the new version.
    Update,
    /// Show the newest Release in the browser: vtop2 cannot update itself.
    OpenReleasePage,
    /// Save this chart's Zoom Level as the one to start with.
    SaveZoom(Panel, ZoomLevel),
}

#[derive(Debug)]
pub struct Dashboard {
    /// The theme on screen: the one in use, or the one being previewed.
    theme: Theme,
    /// Index into `theme::names()` of `theme`.
    theme_index: usize,
    /// The Theme Picker, while it is open.
    picker: Option<ThemePicker>,
    /// The help popup is open.
    help: bool,
    /// The About popup is open.
    about: bool,
    /// Process Details, while open: the group's name and the first process
    /// row shown. Looked up by name on each draw, so it stays live.
    details: Option<(String, usize)>,
    /// The Process List's Sort Order, shown by the header arrow.
    sort: SortOrder,
    /// The Process List is frozen: draw ticks keep the old rows.
    paused: bool,
    /// Draw ticks so far; each one records a Sample per chart.
    position: u64,
    cpu_history: History,
    memory_history: History,
    cpu_zoom: ZoomLevel,
    memory_zoom: ZoomLevel,
    /// The Panel that receives the keys belonging to a Panel.
    focus: Panel,
    /// Every Process Group, in Process List order.
    all_groups: Vec<ProcessGroup>,
    /// The Process Groups shown: all of them, or in full screen those
    /// matching the search.
    groups: Vec<ProcessGroup>,
    rows: Vec<Vec<String>>,
    /// The Process List fills the screen (the maximize icon).
    full_screen: bool,
    /// The full screen Process List's fuzzy search.
    query: String,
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
    /// The Update Notice, once a newer Release is known.
    notice: Option<Notice>,
    /// How long the Notice has been shown, for its shimmer.
    notice_ms: u64,
    /// The Overview is turned on (not `--no-overview`).
    overview: bool,
    /// The Overview fills the screen.
    overview_full: bool,
    /// The Overview's first line shown.
    overview_scroll: usize,
    /// What the Overview shows, once the sensor has read it.
    machine: Option<Machine>,
    /// Running processes, counted even while the Process List is paused.
    process_count: usize,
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
            help: false,
            about: false,
            details: None,
            sort: SortOrder::default(),
            paused: false,
            position: 0,
            cpu_history: History::default(),
            memory_history: History::default(),
            cpu_zoom: ZoomLevel::default(),
            memory_zoom: ZoomLevel::default(),
            focus: Panel::default(),
            all_groups: Vec::new(),
            groups: Vec::new(),
            rows: Vec::new(),
            full_screen: false,
            query: String::new(),
            list: ListState::default(),
            hold_selection: false,
            input: Input::default(),
            mouse,
            size,
            notice: None,
            notice_ms: 0,
            overview: false,
            overview_full: false,
            overview_scroll: 0,
            machine: None,
            process_count: 0,
        }
    }

    /// Turns the Overview on. Without it the screen is vtop's.
    pub fn with_overview(mut self) -> Self {
        self.overview = true;
        self.list.resize(self.visible_rows());
        self
    }

    /// Starts the charts at their saved Zoom Levels.
    pub fn with_zoom(mut self, cpu: ZoomLevel, memory: ZoomLevel) -> Self {
        self.cpu_zoom = cpu;
        self.memory_zoom = memory;
        self
    }

    pub fn set_machine(&mut self, machine: Machine) {
        self.machine = Some(machine);
    }

    /// Counts the Uptime on between the sensor's readings.
    pub fn set_uptime(&mut self, seconds: u64) {
        if let Some(machine) = self.machine.as_mut() {
            machine.uptime = seconds;
        }
    }

    /// Fills the screen with the Overview, or goes back to the dashboard.
    /// Does nothing when the Overview is turned off.
    fn toggle_overview(&mut self) {
        if !self.overview {
            return;
        }
        self.focus = Panel::Overview;
        self.overview_full = !self.overview_full;
        self.overview_scroll = 0;
        self.input.reset();
    }

    fn overview_view(&self) -> Option<OverviewView<'_>> {
        self.overview.then_some(OverviewView {
            machine: self.machine.as_ref(),
            processes: self.process_count,
            scroll: self.overview_scroll,
            full_screen: self.overview_full,
        })
    }

    /// How far the Overview can scroll: the lines that do not fit.
    fn overview_max_scroll(&self) -> usize {
        let layout = self.layout();
        let (Some(view), Some((_, _, _, height))) = (self.overview_view(), layout.overview_text())
        else {
            return 0;
        };
        let lines = ui::overview_lines(&layout, &view).len();
        lines.saturating_sub(height.max(0) as usize)
    }

    /// Scrolls the Overview by `by` lines, within its lines.
    fn scroll_overview(&mut self, by: i64) {
        let max = self.overview_max_scroll() as i64;
        let scroll = self.overview_scroll.min(max as usize) as i64;
        self.overview_scroll = scroll.saturating_add(by).clamp(0, max) as usize;
    }

    /// Keys of the Overview, focused or in Full Screen: arrows and paging
    /// keys scroll, and Enter or Space opens Full Screen. In Full Screen,
    /// Esc, Enter and Space go back, and `←` / `→` and Tab do nothing, as no
    /// other Panel is on screen. Otherwise `←` / `→` move the focus, and so
    /// do `↑` at the first line and `↓` at the last. Other
    /// keys only act when they work in every Panel, so `⌫⌫` cannot kill a
    /// group the user is not looking at.
    fn overview_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let full = self.overview_full;
        let page = self
            .layout()
            .overview_text()
            .map_or(1, |(_, _, _, h)| i64::from(h.max(1)));
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let by = match key.code {
            KeyCode::Esc if full && !ctrl => {
                self.toggle_overview();
                return Vec::new();
            }
            KeyCode::Enter | KeyCode::Char(' ') if !ctrl => {
                self.toggle_overview();
                return Vec::new();
            }
            // At the first or last line, ↑ or ↓ has nothing left to scroll:
            // it moves the focus instead.
            KeyCode::Up if !full && self.overview_scroll == 0 => {
                self.move_focus(Direction::Up);
                return Vec::new();
            }
            KeyCode::Down if !full && self.overview_scroll >= self.overview_max_scroll() => {
                self.move_focus(Direction::Down);
                return Vec::new();
            }
            KeyCode::Up => -1,
            KeyCode::Down => 1,
            KeyCode::PageUp => -page,
            KeyCode::PageDown => page,
            KeyCode::Char('b') if ctrl => -page,
            KeyCode::Char('f') if ctrl => page,
            KeyCode::Char('u') if ctrl => -page / 2,
            KeyCode::Char('d') if ctrl => page / 2,
            KeyCode::Home => i64::MIN / 2,
            KeyCode::End => i64::MAX / 2,
            _ => return self.global_key(key),
        };
        self.scroll_overview(by);
        Vec::new()
    }

    /// Keys of a focused chart: `-` / `+` zoom it out / in and `0` resets
    /// its Zoom Level, which is saved. Arrows move the focus.
    fn chart_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let panel = self.focus;
        let before = if panel == Panel::Cpu {
            self.cpu_zoom
        } else {
            self.memory_zoom
        };
        let mut after = before;
        match key.code {
            _ if key.modifiers.contains(KeyModifiers::CONTROL) => return self.global_key(key),
            KeyCode::Char('+' | '=') => after.zoom_in(),
            KeyCode::Char('-') => after.zoom_out(),
            KeyCode::Char('0') => after = ZoomLevel::default(),
            KeyCode::Up => self.move_focus(Direction::Up),
            KeyCode::Down => self.move_focus(Direction::Down),
            _ => return self.global_key(key),
        }
        if after == before {
            return Vec::new();
        }
        if panel == Panel::Cpu {
            self.cpu_zoom = after;
        } else {
            self.memory_zoom = after;
        }
        vec![Effect::SaveZoom(panel, after)]
    }

    /// A key outside the Process List: only what works in every Panel.
    fn global_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        self.input
            .key(key)
            .into_iter()
            .filter(|action| {
                matches!(
                    action,
                    Action::Quit
                        | Action::OpenThemePicker
                        | Action::OpenHelp
                        | Action::OpenAbout
                        | Action::Update
                        | Action::FocusNext
                        | Action::FocusPrevious
                        | Action::MoveFocus(_)
                )
            })
            .filter_map(|action| self.perform(action))
            .collect()
    }

    /// The layout with every Panel, Full Screen or not.
    fn dashboard_layout(&self) -> Layout {
        Layout::for_view(self.size.0, self.size.1, View::Dashboard, self.overview)
    }

    /// Focuses the Panel `by` places along the Tab order. Not in Full Screen.
    fn cycle_focus(&mut self, by: isize) {
        if self.view() != View::Dashboard {
            return;
        }
        let panels = self.dashboard_layout().panels();
        let at = panels.iter().position(|&p| p == self.focus).unwrap_or(0);
        let next = (at as isize + by).rem_euclid(panels.len() as isize) as usize;
        self.focus = panels[next];
        self.input.reset();
    }

    /// Focuses the Panel beside the Focused Panel. Not in Full Screen.
    fn move_focus(&mut self, direction: Direction) {
        if self.view() != View::Dashboard {
            return;
        }
        if let Some(panel) = self.dashboard_layout().neighbour(self.focus, direction) {
            self.focus = panel;
            self.input.reset();
        }
    }

    /// The screen changed size. A Focused Panel that no longer fits gives the
    /// focus to the CPU Chart, which keeps it when the screen grows again.
    fn resize(&mut self, width: u16, height: u16) {
        self.size = (width, height);
        if !self.dashboard_layout().panels().contains(&self.focus) {
            self.focus = Panel::Cpu;
        }
        // vtop rebuilt its list on resize, losing the selection, and left
        // the Footer and load average where they were. vtop2 keeps the
        // selection in view and lays everything out again.
        self.list.resize(self.visible_rows());
    }

    pub fn set_notice(&mut self, notice: Notice) {
        self.notice = Some(notice);
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    /// Moves the Notice's shimmer to `ms` after it appeared.
    pub fn animate(&mut self, ms: u64) {
        self.notice_ms = ms;
    }

    /// What a click on the Update Notice asks for, if `(x, y)` is on it.
    fn notice_click(&self, x: i32, y: i32) -> Option<Effect> {
        let notice = self.notice.as_ref()?;
        let (row, columns, _) = ui::notice_area(&self.layout(), self.focus, notice);
        (y == row && columns.contains(&x)).then_some({
            if notice.can_update {
                Effect::Update
            } else {
                Effect::OpenReleasePage
            }
        })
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
        if let Some(groups) = groups {
            self.process_count = groups.iter().map(|g| g.count).sum();
        }
        if self.paused {
            return;
        }
        self.replace_groups(groups.map(<[ProcessGroup]>::to_vec));
    }

    /// blessed's `setItems` with new rows (or the same rows again), keeping
    /// the selection on its Process Group once the user has chosen one.
    fn replace_groups(&mut self, groups: Option<Vec<ProcessGroup>>) {
        let selected = self
            .groups
            .get(self.list.selected())
            .filter(|_| self.hold_selection)
            .map(|g| g.command.clone());
        if let Some(groups) = groups {
            self.all_groups = groups;
        }
        self.show(selected);
    }

    /// Fills `groups` and `rows` from `all_groups` and the search, then
    /// selects `keep`'s row if it is still shown.
    fn show(&mut self, keep: Option<String>) {
        self.groups = if self.full_screen {
            // Closer matches first; the Sort Order within each rank.
            let mut ranked: Vec<(u8, &ProcessGroup)> = self
                .all_groups
                .iter()
                .filter_map(|g| Some((fuzzy::rank(&self.query, &g.command)?, g)))
                .collect();
            ranked.sort_by_key(|(rank, _)| *rank);
            ranked.into_iter().map(|(_, g)| g.clone()).collect()
        } else {
            self.all_groups.clone()
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let full_screen = self.full_screen;
        self.rows = self
            .groups
            .iter()
            .map(|g| table_row(g, full_screen, now))
            .collect();
        let keep = keep.and_then(|name| self.groups.iter().position(|g| g.command == name));
        self.list
            .set_items(self.groups.len(), keep, self.visible_rows());
    }

    /// The selected Process Group's name.
    fn selected_name(&self) -> Option<String> {
        self.groups
            .get(self.list.selected())
            .map(|g| g.command.clone())
    }

    /// Fills the screen with the Process List, or goes back, keeping the
    /// selection on its Process Group. The search starts empty each time.
    fn toggle_full_screen(&mut self) {
        let selected = self.selected_name();
        self.full_screen = !self.full_screen;
        self.query.clear();
        self.input.reset();
        self.show(selected);
    }

    /// The search changed: the best match is the first row shown.
    fn search_changed(&mut self) {
        self.input.reset();
        self.show(None);
        self.list.select(0, self.visible_rows());
    }

    /// Keys the full screen Process List handles itself: typing searches,
    /// `⌫` edits the search while it has text, and Esc clears the search or
    /// goes back. Other keys act as usual (`None`), Space going back. The
    /// search takes no spaces: matching ignores them.
    fn full_screen_key(&mut self, key: KeyEvent) -> Option<Vec<Effect>> {
        if key.modifiers.contains(KeyModifiers::CONTROL) || key.kind != KeyEventKind::Press {
            return None;
        }
        match key.code {
            KeyCode::Esc if self.query.is_empty() => self.toggle_full_screen(),
            KeyCode::Esc => {
                self.query.clear();
                self.search_changed();
            }
            KeyCode::Backspace if !self.query.is_empty() => {
                self.query.pop();
                self.search_changed();
            }
            KeyCode::Char(c) if !"[]|\\?{}! ".contains(c) => {
                self.query.push(c);
                self.search_changed();
            }
            _ => return None,
        }
        Some(Vec::new())
    }

    /// Selects the next Process Group after the selected one whose name
    /// starts with `c`, ignoring case, wrapping around.
    fn find(&mut self, c: char) {
        let len = self.groups.len();
        let start = self.list.selected();
        let wanted: String = c.to_lowercase().collect();
        let found = (1..=len).map(|step| (start + step) % len).find(|&i| {
            self.groups[i]
                .command
                .chars()
                .next()
                .is_some_and(|first| first.to_lowercase().collect::<String>() == wanted)
        });
        if let Some(index) = found {
            self.hold_selection = true;
            self.list.select(index as i64, self.visible_rows());
        }
    }

    /// Switches the Sort Order. While paused the frozen rows are re-sorted
    /// here, as the sensor's fresh rows are not shown.
    fn sort_by(&mut self, sort: SortOrder) -> Option<Effect> {
        if sort == self.sort {
            return None;
        }
        self.sort = sort;
        if self.paused {
            sort_groups(&mut self.all_groups, sort);
            let selected = self.selected_name().filter(|_| self.hold_selection);
            self.show(selected);
        }
        Some(Effect::Sort(sort))
    }

    /// After a Sort Order change: select the first row, as vtop did 200 ms
    /// after `c` / `m`.
    pub fn select_first(&mut self) {
        self.hold_selection = false;
        self.list.select(0, self.visible_rows());
    }

    pub fn handle_event(&mut self, event: Event) -> Vec<Effect> {
        if self.help {
            let (close, effects) = self.text_popup_event(event, &[KeyCode::Char('?')]);
            self.help = !close;
            return effects;
        }
        if self.about {
            let (close, effects) =
                self.text_popup_event(event, &[KeyCode::Char('.'), KeyCode::F(1)]);
            self.about = !close;
            return effects;
        }
        if self.details.is_some() {
            return self.details_event(event);
        }
        if self.picker.is_some() {
            return self.picker_event(event);
        }
        if let Event::Mouse(mouse) = event
            && self.mouse
        {
            let (x, y) = (i32::from(mouse.column), i32::from(mouse.row));
            let layout = self.layout();
            let on = |area: Option<ui::Area>| {
                area.is_some_and(|(l, t, w, h)| x >= l && x < l + w && y >= t && y < t + h)
            };
            match mouse.kind {
                MouseEventKind::Up(MouseButton::Left) => {
                    if let Some((row, columns)) = layout.overview_icon()
                        && y == row
                        && columns.contains(&x)
                    {
                        self.toggle_overview();
                        return Vec::new();
                    }
                    let (row, columns) = layout.icon();
                    if !self.overview_full && y == row && columns.contains(&x) {
                        self.focus = Panel::ProcessList;
                        self.toggle_full_screen();
                        return Vec::new();
                    }
                    if let Some(effect) = self.notice_click(x, y) {
                        return vec![effect];
                    }
                    if let Some(panel) = layout.panel_at(x, y)
                        && self.view() == View::Dashboard
                        && panel != self.focus
                    {
                        self.focus = panel;
                        self.input.reset();
                    }
                }
                MouseEventKind::ScrollDown if on(layout.overview) => {
                    self.scroll_overview(1);
                    return Vec::new();
                }
                MouseEventKind::ScrollUp if on(layout.overview) => {
                    self.scroll_overview(-1);
                    return Vec::new();
                }
                _ => {}
            }
            if self.overview_full {
                return Vec::new();
            }
        }
        if let Event::Key(key) = event {
            if key.kind != KeyEventKind::Press {
                return Vec::new();
            }
            if self.overview_full || (!self.full_screen && self.focus == Panel::Overview) {
                return self.overview_key(key);
            }
            if !self.full_screen && matches!(self.focus, Panel::Cpu | Panel::Memory) {
                return self.chart_key(key);
            }
            // At the first or last row, ↑ or ↓ has nothing left to move: it
            // moves the focus instead.
            let plain = key.modifiers.is_empty();
            let last = self.groups.len().saturating_sub(1);
            if !self.full_screen && plain {
                let edge = match key.code {
                    KeyCode::Up if self.list.selected() == 0 => Some(Direction::Up),
                    KeyCode::Down if self.list.selected() >= last => Some(Direction::Down),
                    _ => None,
                };
                if let Some(direction) = edge {
                    self.move_focus(direction);
                    return Vec::new();
                }
            }
            if self.full_screen
                && let Some(effects) = self.full_screen_key(key)
            {
                return effects;
            }
        }
        let actions = match event {
            Event::Key(key) => self.input.key(key),
            Event::Mouse(mouse) if self.mouse => {
                self.input
                    .mouse(mouse, self.layout().list_area(), self.list.base())
            }
            Event::Resize(width, height) => {
                self.resize(width, height);
                Vec::new()
            }
            _ => Vec::new(),
        };
        actions
            .into_iter()
            .filter_map(|action| self.perform(action))
            .collect()
    }

    /// The group Process Details is about, if it still exists.
    fn details_group(&self) -> Option<&ProcessGroup> {
        let (name, _) = self.details.as_ref()?;
        self.groups.iter().find(|g| &g.command == name)
    }

    /// Process Details takes every key and click. `⌫` / `Delete` or the Kill
    /// button kills the group (the popup is the confirmation, so one press);
    /// Esc, Enter, `q`, Close or a click outside close it; arrows scroll.
    fn details_event(&mut self, event: Event) -> Vec<Effect> {
        let (cols, rows) = self.size;
        let count = self.details_group().map_or(0, |g| g.processes.len());
        let visible = details::visible_rows(cols, rows, count);
        enum Do {
            Scroll(i64),
            Kill,
            Close,
            Nothing,
        }
        let what = match event {
            Event::Key(KeyEvent {
                code,
                modifiers,
                kind: KeyEventKind::Press,
                ..
            }) => match code {
                KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => {
                    return vec![Effect::Quit];
                }
                KeyCode::Backspace | KeyCode::Delete => Do::Kill,
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'Q') => Do::Close,
                KeyCode::Up => Do::Scroll(-1),
                KeyCode::Down => Do::Scroll(1),
                KeyCode::PageUp => Do::Scroll(-(visible as i64)),
                KeyCode::PageDown => Do::Scroll(visible as i64),
                KeyCode::Home | KeyCode::Left => Do::Scroll(i64::MIN / 2),
                KeyCode::End | KeyCode::Right => Do::Scroll(i64::MAX / 2),
                _ => Do::Nothing,
            },
            Event::Mouse(mouse) if self.mouse => {
                let (x, y) = (i32::from(mouse.column), i32::from(mouse.row));
                match mouse.kind {
                    MouseEventKind::ScrollDown => Do::Scroll(1),
                    MouseEventKind::ScrollUp => Do::Scroll(-1),
                    MouseEventKind::Up(MouseButton::Left) => {
                        match details::click(cols, rows, count, x, y) {
                            details::Click::Kill => Do::Kill,
                            details::Click::Close | details::Click::Outside => Do::Close,
                            details::Click::Inside => Do::Nothing,
                        }
                    }
                    _ => Do::Nothing,
                }
            }
            Event::Resize(width, height) => {
                self.resize(width, height);
                Do::Scroll(0)
            }
            _ => Do::Nothing,
        };
        match what {
            Do::Kill => {
                // Nothing to kill once the group has exited.
                let Some(group) = self.details_group().cloned() else {
                    return Vec::new();
                };
                self.details = None;
                vec![Effect::Kill(group)]
            }
            Do::Close => {
                self.details = None;
                Vec::new()
            }
            Do::Scroll(by) => {
                let (cols, rows) = self.size;
                let max_scroll = count.saturating_sub(details::visible_rows(cols, rows, count));
                if let Some((_, scroll)) = self.details.as_mut() {
                    *scroll = (*scroll as i64)
                        .saturating_add(by)
                        .clamp(0, max_scroll as i64) as usize;
                }
                Vec::new()
            }
            Do::Nothing => Vec::new(),
        }
    }

    /// Help and About close on Esc, Enter, `q`, the keys that open them or
    /// a click, and take every other key. Returns whether to close.
    fn text_popup_event(&mut self, event: Event, openers: &[KeyCode]) -> (bool, Vec<Effect>) {
        let close = match event {
            Event::Key(KeyEvent {
                code,
                modifiers,
                kind: KeyEventKind::Press,
                ..
            }) => match code {
                KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => {
                    return (false, vec![Effect::Quit]);
                }
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'Q') => true,
                _ => openers.contains(&code),
            },
            Event::Mouse(mouse) => {
                self.mouse && mouse.kind == MouseEventKind::Up(MouseButton::Left)
            }
            Event::Resize(width, height) => {
                self.resize(width, height);
                false
            }
            _ => false,
        };
        (close, Vec::new())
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
                KeyCode::Up => ListCommand::Move(-1),
                KeyCode::Down => ListCommand::Move(1),
                KeyCode::Left | KeyCode::Home => ListCommand::First,
                KeyCode::Right | KeyCode::End => ListCommand::Last,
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
                picker.resize(picker::visible_rows(width, height));
                self.resize(width, height);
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
            Action::Sort(sort) => return self.sort_by(sort),
            Action::HeaderClick(x) => {
                let column = ui::header_column(&self.layout(), self.sort, x)?;
                return self.sort_by(self.sort.clicked(column));
            }
            Action::Find(c) => self.find(c),
            Action::TogglePause => self.paused = !self.paused,
            Action::OpenHelp => self.help = true,
            Action::OpenAbout => self.about = true,
            Action::Update => {
                return self
                    .notice
                    .as_ref()
                    .filter(|n| n.can_update)
                    .map(|_| Effect::Update);
            }
            Action::OpenDetails => {
                self.details = self
                    .groups
                    .get(self.list.selected())
                    .map(|g| (g.command.clone(), 0));
                // Opening the details of a row counts as choosing it.
                self.hold_selection |= self.details.is_some();
            }
            Action::FocusNext => self.cycle_focus(1),
            Action::FocusPrevious => self.cycle_focus(-1),
            Action::MoveFocus(direction) => self.move_focus(direction),
            Action::ToggleFullScreen => self.toggle_full_screen(),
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
            notice: self.notice.as_ref().map(|n| (n, self.notice_ms)),
            picker: self.picker.as_ref().map(|p| PickerView {
                selected: p.selected(),
                scroll: p.scroll(),
            }),
            hostname,
            load_average,
            clock,
            cpu: &self.cpu_history,
            memory: &self.memory_history,
            cpu_zoom: self.cpu_zoom,
            memory_zoom: self.memory_zoom,
            focus: self.focus,
            show_focus: true,
            rows: &self.rows,
            selected: self.list.selected(),
            scroll: self.list.base(),
            sort: self.sort,
            paused: self.paused,
            help: self.help,
            about: self.about,
            overview: self.overview_view(),
            full_screen: self.full_screen.then(|| SearchView {
                query: &self.query,
                shown: self.groups.len(),
                total: self.all_groups.len(),
            }),
            details: self.details.as_ref().map(|(name, scroll)| DetailsView {
                command: name,
                group: self.details_group(),
                scroll: *scroll,
            }),
        }
    }

    fn view(&self) -> View {
        if self.overview_full {
            View::FullScreenOverview
        } else if self.full_screen {
            View::FullScreenList
        } else {
            View::Dashboard
        }
    }

    fn layout(&self) -> Layout {
        Layout::for_view(self.size.0, self.size.1, self.view(), self.overview)
    }

    /// Rows the Process List shows at the current screen size: on the
    /// dashboard while the Overview hides it.
    fn visible_rows(&self) -> i64 {
        let view = match self.view() {
            View::FullScreenOverview => View::Dashboard,
            view => view,
        };
        Layout::for_view(self.size.0, self.size.1, view, self.overview).list_height() as i64
    }
}

/// A Process List row: vtop's four columns, and in full screen the group's
/// resident memory, its user(s) and when its first process started.
fn table_row(group: &ProcessGroup, full_screen: bool, now: u64) -> Vec<String> {
    let mut row = vec![
        group.command.clone(),
        group.cpu_percent.clone(),
        group.count.to_string(),
        group.memory_percent.clone(),
    ];
    if full_screen {
        let bytes = group.processes.iter().map(|p| p.memory_bytes).sum();
        let mut users: Vec<&str> = Vec::new();
        for process in &group.processes {
            if !process.user.is_empty() && !users.contains(&process.user.as_str()) {
                users.push(&process.user);
            }
        }
        let user = match users.as_slice() {
            [] => "?".to_owned(),
            [one] => (*one).to_owned(),
            [first, rest @ ..] => format!("{first} +{}", rest.len()),
        };
        let start = group
            .processes
            .iter()
            .map(|p| p.start_time)
            .filter(|&t| t > 0)
            .min()
            .unwrap_or(0);
        row.extend([details::bytes(bytes), user, details::started(start, now)]);
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::TermColour;
    use crate::sensors::{ProcessSample, SortColumn};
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
            processes: Vec::new(),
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
        press(&mut dashboard, KeyCode::Char('\\'));
        assert!(dashboard.picker.is_some());
        press(&mut dashboard, KeyCode::Down); // prism
        assert_eq!(dashboard.theme, Theme::by_name("prism").unwrap());
        press(&mut dashboard, KeyCode::End); // wizard
        press(&mut dashboard, KeyCode::Down); // stays on the last theme
        assert_eq!(dashboard.theme, Theme::by_name("wizard").unwrap());
        assert_eq!(
            press(&mut dashboard, KeyCode::Enter),
            vec![Effect::SaveTheme("wizard".into())]
        );
        assert!(dashboard.picker.is_none());
        assert_eq!(dashboard.theme, Theme::by_name("wizard").unwrap());
        // Reopening starts on the theme now in use.
        press(&mut dashboard, KeyCode::Char('\\'));
        assert_eq!(dashboard.picker.as_ref().unwrap().selected(), 28);
    }

    fn with_notice(can_update: bool) -> Dashboard {
        let mut dashboard = Dashboard::new("parallax", true, (120, 24));
        dashboard.set_notice(Notice {
            version: "9.9.9".into(),
            can_update,
            skipped: false,
        });
        dashboard
    }

    fn click(dashboard: &mut Dashboard, column: u16, row: u16) -> Vec<Effect> {
        dashboard.handle_event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }))
    }

    #[test]
    fn the_update_notice_takes_the_urls_place() {
        let plain = Dashboard::new("parallax", true, (120, 24));
        assert!(screen_text(&plain, 120, 24)[23].contains(ui::PROJECT_URL));
        let footer = screen_text(&with_notice(true), 120, 24)[23].clone();
        assert!(footer.ends_with("⬆ 9.9.9 available · press ! to update "));
        assert!(!footer.contains("github.com"));
        let footer = screen_text(&with_notice(false), 120, 24)[23].clone();
        assert!(footer.ends_with("⬆ 9.9.9 available "));
    }

    #[test]
    fn bang_and_a_click_update_when_vtop2_can() {
        let mut dashboard = with_notice(true);
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('!')),
            vec![Effect::Update]
        );
        assert_eq!(click(&mut dashboard, 110, 23), vec![Effect::Update]);
        assert_eq!(click(&mut dashboard, 10, 23), vec![]);
        // Also from the full screen list, where typing searches.
        dashboard.toggle_full_screen();
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('!')),
            vec![Effect::Update]
        );
    }

    #[test]
    fn a_manual_install_only_opens_the_release_page() {
        let mut dashboard = with_notice(false);
        assert_eq!(press(&mut dashboard, KeyCode::Char('!')), vec![]);
        assert_eq!(
            click(&mut dashboard, 115, 23),
            vec![Effect::OpenReleasePage]
        );
    }

    #[test]
    fn bang_does_nothing_without_a_newer_release() {
        let mut dashboard = Dashboard::new("parallax", true, (120, 24));
        assert_eq!(press(&mut dashboard, KeyCode::Char('!')), vec![]);
        assert_eq!(click(&mut dashboard, 110, 23), vec![]);
    }

    #[test]
    fn esc_restores_the_theme_and_does_not_quit() {
        let mut dashboard = Dashboard::new("nord", true, (80, 24));
        press(&mut dashboard, KeyCode::Char('\\'));
        press(&mut dashboard, KeyCode::Home); // acid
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
        press(&mut dashboard, KeyCode::Char('\\'));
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
        press(&mut dashboard, KeyCode::Char('\\'));
        assert_eq!(
            dashboard.handle_event(Event::Key(ctrl_c)),
            vec![Effect::Quit]
        );
    }

    #[test]
    fn popup_lists_every_theme_and_the_buttons() {
        let mut dashboard = Dashboard::new("gruvbox", true, (80, 24));
        press(&mut dashboard, KeyCode::Char('\\'));
        let text = screen_text(&dashboard, 80, 24);
        let cells =
            |y: usize, x: usize, n: usize| text[y].chars().skip(x).take(n).collect::<String>();
        assert_eq!(cells(1, 24, 32), format!("┌─ Theme {}┐", "─".repeat(22)));
        assert_eq!(cells(2, 25, 30), format!(" acid{}", " ".repeat(25)));
        // 18 of the themes fit; the rest scroll into view.
        assert_eq!(cells(19, 25, 30), format!(" nord{}", " ".repeat(25)));
        assert_eq!(cells(20, 25, 30), " ".repeat(30));
        assert_eq!(cells(21, 24, 32), "│  Enter  Apply    Esc  Cancel │");
        assert_eq!(cells(22, 24, 32), format!("└{}┘", "─".repeat(30)));
        let screen = render(&dashboard.model("host", [0.0; 3], (0, 0, 0)), 80, 24);
        let theme = Theme::by_name("gruvbox").unwrap();
        // gruvbox (the 14th theme) is highlighted in gruvbox's colours.
        assert_eq!(screen.get(26, 15).unwrap().0.bg, theme.selected_bg);
        assert_eq!(screen.get(26, 14).unwrap().0.bg, theme.item_bg);
        // The key chips are black on white, like the Footer's.
        let chip = screen.get(27, 21).unwrap();
        assert_eq!(
            (chip.1, chip.0.fg, chip.0.bg),
            ('E', TermColour::Indexed(0), TermColour::Indexed(7))
        );
    }

    #[test]
    fn small_terminal_scrolls_the_picker() {
        let mut dashboard = Dashboard::new("wizard", true, (40, 8));
        press(&mut dashboard, KeyCode::Char('\\'));
        let picker = dashboard.picker.as_ref().unwrap();
        assert_eq!((picker.selected(), picker.scroll()), (28, 27)); // 2 rows visible
        dashboard.handle_event(Event::Resize(80, 24));
        press(&mut dashboard, KeyCode::Up);
        let text = screen_text(&dashboard, 80, 24);
        assert!(text[18].contains(" velvet "), "{}", text[18]);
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
        press(&mut dashboard, KeyCode::Char('\\'));
        // parallax is the 19th theme, so the list starts one row down: amber
        // is on the first row.
        click(&mut dashboard, 30, 3); // becca
        assert_eq!(dashboard.theme, Theme::by_name("becca").unwrap());
        assert_eq!(click(&mut dashboard, 50, 21), vec![]); // Cancel saves nothing
        assert!(dashboard.picker.is_none());
        assert_eq!(dashboard.theme, Theme::by_name("parallax").unwrap());
        press(&mut dashboard, KeyCode::Char('\\'));
        click(&mut dashboard, 30, 18); // nord
        assert_eq!(
            click(&mut dashboard, 28, 21),
            vec![Effect::SaveTheme("nord".into())]
        );
        assert!(dashboard.picker.is_none());
        assert_eq!(dashboard.theme, Theme::by_name("nord").unwrap());
        // With --no-mouse, clicks do nothing.
        let mut dashboard = Dashboard::new("parallax", false, (80, 24));
        press(&mut dashboard, KeyCode::Char('\\'));
        click(&mut dashboard, 30, 4);
        assert_eq!(dashboard.theme, Theme::by_name("parallax").unwrap());
    }

    fn commands(dashboard: &Dashboard) -> Vec<&str> {
        dashboard
            .groups
            .iter()
            .map(|g| g.command.as_str())
            .collect()
    }

    fn selected(dashboard: &Dashboard) -> &str {
        &dashboard.groups[dashboard.list.selected()].command
    }

    fn listed(names: &[&str]) -> Vec<ProcessGroup> {
        names.iter().map(|name| group(name)).collect()
    }

    #[test]
    fn letters_find_the_next_process_by_first_letter() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        let groups = listed(&["chrome", "zsh", "Code", "cargo", "bash"]);
        dashboard.tick(None, None, Some(&groups));
        press(&mut dashboard, KeyCode::Char('c'));
        assert_eq!(selected(&dashboard), "Code"); // the next one after row 0
        press(&mut dashboard, KeyCode::Char('C'));
        assert_eq!(selected(&dashboard), "cargo"); // case-insensitive
        press(&mut dashboard, KeyCode::Char('c'));
        assert_eq!(selected(&dashboard), "chrome"); // wraps around
        press(&mut dashboard, KeyCode::Char('x'));
        assert_eq!(selected(&dashboard), "chrome"); // no match: stays
        press(&mut dashboard, KeyCode::Char('b'));
        assert_eq!(selected(&dashboard), "bash");
        // Finding counts as choosing: the selection follows the group.
        let reordered = listed(&["bash", "chrome", "zsh", "Code", "cargo"]);
        dashboard.tick(None, None, Some(&reordered));
        assert_eq!(selected(&dashboard), "bash");
    }

    #[test]
    fn two_deletes_kill_the_selected_group() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        dashboard.tick(None, None, Some(&listed(&["a", "b"])));
        press(&mut dashboard, KeyCode::Down);
        assert_eq!(press(&mut dashboard, KeyCode::Backspace), vec![]);
        assert_eq!(
            press(&mut dashboard, KeyCode::Backspace),
            vec![Effect::Kill(group("b"))]
        );
        press(&mut dashboard, KeyCode::Delete);
        assert_eq!(
            press(&mut dashboard, KeyCode::Delete),
            vec![Effect::Kill(group("b"))]
        );
    }

    #[test]
    fn pause_freezes_the_process_list_but_not_the_charts() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        dashboard.tick(Some(10), Some(20), Some(&listed(&["a", "b"])));
        press(&mut dashboard, KeyCode::Char('|'));
        dashboard.tick(Some(90), Some(20), Some(&listed(&["x", "y", "z"])));
        assert_eq!(commands(&dashboard), ["a", "b"]);
        let text = screen_text(&dashboard, 80, 24);
        assert!(text[13].contains("Process List ❚❚"), "{}", text[13]);
        assert!(
            text[2].contains("90%"),
            "the CPU Chart kept going: {}",
            text[2]
        );
        // Sorting while paused re-sorts the frozen rows.
        let mut frozen = listed(&["a", "b"]);
        frozen[1].memory = 5.0;
        dashboard.all_groups = frozen;
        assert_eq!(
            press(&mut dashboard, KeyCode::Char(']')),
            vec![Effect::Sort(SortOrder::MEMORY)]
        );
        assert_eq!(commands(&dashboard), ["b", "a"]);
        press(&mut dashboard, KeyCode::Char('|'));
        dashboard.tick(None, None, Some(&listed(&["x", "y", "z"])));
        assert_eq!(commands(&dashboard), ["x", "y", "z"]);
        assert!(screen_text(&dashboard, 80, 24)[13].contains("Process List ━"));
    }

    #[test]
    fn sort_keys_only_send_changes() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        assert_eq!(press(&mut dashboard, KeyCode::Char('[')), vec![]);
        assert_eq!(
            press(&mut dashboard, KeyCode::Char(']')),
            vec![Effect::Sort(SortOrder::MEMORY)]
        );
        assert_eq!(press(&mut dashboard, KeyCode::Char(']')), vec![]);
    }

    #[test]
    fn clicking_headers_sorts_and_moves_the_arrow() {
        let click = |dashboard: &mut Dashboard, column: u16| {
            dashboard.handle_event(Event::Mouse(MouseEvent {
                kind: MouseEventKind::Up(MouseButton::Left),
                column,
                row: 14, // the header row at 80x24
                modifiers: KeyModifiers::NONE,
            }))
        };
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        let header = |dashboard: &Dashboard| screen_text(dashboard, 80, 24)[14].clone();
        assert!(
            header(&dashboard).contains("┃ Command       CPU % ▼ Count Memory % ┃"),
            "{}",
            header(&dashboard)
        );
        // The table starts at column 41: Command spans 41..54.
        let command = SortOrder {
            column: SortColumn::Command,
            descending: false,
        };
        assert_eq!(click(&mut dashboard, 45), vec![Effect::Sort(command)]);
        assert!(
            header(&dashboard).contains("Command ▲"),
            "{}",
            header(&dashboard)
        );
        let reversed = SortOrder {
            descending: true,
            ..command
        };
        assert_eq!(click(&mut dashboard, 45), vec![Effect::Sort(reversed)]);
        assert!(header(&dashboard).contains("Command ▼"));
        // Count: the header text is " Count" right after "CPU %".
        let x = header(&dashboard).find("Count").unwrap();
        let x = header(&dashboard)[..x].chars().count() as u16;
        let count = SortOrder {
            column: SortColumn::Count,
            descending: true,
        };
        assert_eq!(click(&mut dashboard, x), vec![Effect::Sort(count)]);
        assert!(header(&dashboard).contains("Count ▼"));
    }

    #[test]
    fn help_lists_the_keys_and_takes_every_key_until_closed() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        dashboard.tick(None, None, Some(&listed(&["a", "b"])));
        press(&mut dashboard, KeyCode::Char('?'));
        let text = screen_text(&dashboard, 80, 24);
        let cells = |y: usize| text[y].chars().skip(12).take(56).collect::<String>();
        assert!(cells(0).starts_with("┌─ Help ─"), "{}", cells(0));
        assert_eq!(cells(1), format!("│ Every panel{}│", " ".repeat(42)));
        for (y, line) in [
            (2, "  Tab Shift+Tab   Next / previous panel"),
            (4, "  Space           Full screen / back"),
            (8, " Process List"),
            (12, "  Enter           Process details"),
            (16, " Overview"),
            (19, "  - + 0           Zoom out / in / reset"),
            (21, " Esc  Close"),
        ] {
            assert!(cells(y).contains(line), "{y}: {}", cells(y));
        }
        assert!(!text.iter().any(|line| line.contains("Click a header")));
        // Keys don't leak: ↓ doesn't move, ⌫⌫ doesn't kill.
        for code in [KeyCode::Down, KeyCode::Backspace, KeyCode::Backspace] {
            assert_eq!(press(&mut dashboard, code), vec![]);
        }
        assert_eq!(dashboard.list.selected(), 0);
        // q closes help rather than quitting; then q quits.
        assert_eq!(press(&mut dashboard, KeyCode::Char('q')), vec![]);
        assert!(!dashboard.help);
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('q')),
            vec![Effect::Quit]
        );
        for close in [KeyCode::Esc, KeyCode::Enter, KeyCode::Char('?')] {
            press(&mut dashboard, KeyCode::Char('?'));
            press(&mut dashboard, close);
            assert!(!dashboard.help, "{close:?} closes help");
        }
    }

    #[test]
    fn about_takes_every_key_until_closed() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        dashboard.tick(None, None, Some(&listed(&["a", "b"])));
        press(&mut dashboard, KeyCode::F(1));
        let text = screen_text(&dashboard, 80, 24).join("\n");
        for expected in [
            "┌─ About ─",
            concat!("vtop2 ", env!("CARGO_PKG_VERSION")),
            "Author    Võ Quang Hoà",
            "License   MIT",
            "Website   github.com/voquanghoa/vtop2",
            " Esc  Close",
        ] {
            assert!(text.contains(expected), "{expected:?} in\n{text}");
        }
        // Keys don't leak: ↓ doesn't move, ⌫⌫ doesn't kill, ? opens nothing.
        for code in [
            KeyCode::Down,
            KeyCode::Backspace,
            KeyCode::Backspace,
            KeyCode::Char('?'),
        ] {
            assert_eq!(press(&mut dashboard, code), vec![]);
        }
        assert!(dashboard.about && !dashboard.help);
        assert_eq!(dashboard.list.selected(), 0);
        for close in [
            KeyCode::Esc,
            KeyCode::Enter,
            KeyCode::Char('q'),
            KeyCode::Char('.'),
            KeyCode::F(1),
        ] {
            dashboard.about = true;
            assert_eq!(press(&mut dashboard, close), vec![]);
            assert!(!dashboard.about, "{close:?} closes About");
        }
        // Neither key does anything while another popup is open.
        press(&mut dashboard, KeyCode::Char('?'));
        for code in [KeyCode::F(1), KeyCode::Char('.')] {
            press(&mut dashboard, code);
            assert!(dashboard.help && !dashboard.about, "{code:?}");
        }
        press(&mut dashboard, KeyCode::Esc);
        // In the full screen Process List `.` is typed into the search, and
        // F1 shows About.
        dashboard.toggle_full_screen();
        press(&mut dashboard, KeyCode::Char('.'));
        assert!(!dashboard.about);
        assert_eq!(dashboard.query, ".");
        press(&mut dashboard, KeyCode::F(1));
        assert!(dashboard.about);
    }

    /// A group of `n` processes with PIDs 100, 101, …
    fn group_of(command: &str, n: u32) -> ProcessGroup {
        let processes: Vec<ProcessSample> = (0..n)
            .map(|i| ProcessSample {
                pid: 100 + i,
                command: command.into(),
                cpu: f64::from(i),
                memory_bytes: 2 * 1024 * 1024,
                user: "alice".into(),
                command_line: format!("/usr/bin/{command} --worker {i}"),
                ..ProcessSample::default()
            })
            .collect();
        ProcessGroup {
            command: command.into(),
            cpu_percent: "1.5".into(),
            count: n as usize,
            memory_percent: "0.4".into(),
            pids: processes.iter().map(|p| p.pid).collect(),
            processes,
            ..ProcessGroup::default()
        }
    }

    #[test]
    fn enter_shows_details_of_the_selected_group() {
        let mut dashboard = Dashboard::new("parallax", true, (120, 40));
        dashboard.tick(
            None,
            None,
            Some(&[group_of("zsh", 1), group_of("chrome", 3)]),
        );
        press(&mut dashboard, KeyCode::Down);
        press(&mut dashboard, KeyCode::Enter);
        let text = screen_text(&dashboard, 120, 40).join("\n");
        assert!(text.contains("┌─ chrome ─"), "{text}");
        assert!(
            text.contains("3 processes   CPU 1.5%   Memory 0.4% (6 MB)"),
            "{text}"
        );
        assert!(text.contains("PID     User        CPU %  Memory   Started  Command"));
        // Busiest process first.
        let rows: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("/usr/bin/chrome"))
            .collect();
        assert_eq!(rows.len(), 3);
        assert!(
            rows[0].contains("102     alice       2.0    2 MB"),
            "{}",
            rows[0]
        );
        assert!(text.contains(" ⌫  Kill    "), "{text}");
        assert!(text.contains(" Esc  Close"));
        // Keys don't reach the list while it is open.
        press(&mut dashboard, KeyCode::Up);
        assert_eq!(dashboard.list.selected(), 1);
    }

    #[test]
    fn one_delete_or_the_kill_button_kills_the_group() {
        let mut dashboard = Dashboard::new("parallax", true, (120, 40));
        let chrome = group_of("chrome", 3);
        dashboard.tick(None, None, Some(std::slice::from_ref(&chrome)));
        press(&mut dashboard, KeyCode::Enter);
        assert_eq!(
            press(&mut dashboard, KeyCode::Backspace),
            vec![Effect::Kill(chrome.clone())]
        );
        assert!(dashboard.details.is_none());

        press(&mut dashboard, KeyCode::Enter);
        let (y, kill, _) = details::buttons(120, 40, 3);
        let click = |dashboard: &mut Dashboard, x: i32, y: i32| {
            dashboard.handle_event(Event::Mouse(MouseEvent {
                kind: MouseEventKind::Up(MouseButton::Left),
                column: x as u16,
                row: y as u16,
                modifiers: KeyModifiers::NONE,
            }))
        };
        assert_eq!(
            click(&mut dashboard, kill.start, y),
            vec![Effect::Kill(chrome)]
        );
        // Close, Esc, q and a click outside just close.
        for close in [KeyCode::Esc, KeyCode::Char('q'), KeyCode::Enter] {
            press(&mut dashboard, KeyCode::Enter);
            assert_eq!(press(&mut dashboard, close), vec![]);
            assert!(dashboard.details.is_none(), "{close:?}");
        }
        press(&mut dashboard, KeyCode::Enter);
        assert_eq!(click(&mut dashboard, 0, 0), vec![]);
        assert!(dashboard.details.is_none());
    }

    #[test]
    fn details_stay_live_and_say_when_the_group_exits() {
        let mut dashboard = Dashboard::new("parallax", true, (120, 40));
        dashboard.tick(None, None, Some(&[group_of("chrome", 2)]));
        press(&mut dashboard, KeyCode::Enter);
        dashboard.tick(
            None,
            None,
            Some(&[group_of("zsh", 1), group_of("chrome", 3)]),
        );
        assert!(
            screen_text(&dashboard, 120, 40)
                .join("\n")
                .contains("3 processes")
        );
        dashboard.tick(None, None, Some(&[group_of("zsh", 1)]));
        let text = screen_text(&dashboard, 120, 40).join("\n");
        assert!(
            text.contains("This process group is no longer running."),
            "{text}"
        );
        assert!(!text.contains(" ⌫  Kill"), "{text}");
        assert_eq!(press(&mut dashboard, KeyCode::Backspace), vec![]);
    }

    #[test]
    fn long_groups_scroll() {
        let mut dashboard = Dashboard::new("parallax", true, (80, 24));
        dashboard.tick(None, None, Some(&[group_of("helper", 40)]));
        press(&mut dashboard, KeyCode::Enter);
        let label = |dashboard: &Dashboard| screen_text(dashboard, 80, 24)[1].clone();
        assert!(
            label(&dashboard).contains(" helper (1–15 of 40) "),
            "{}",
            label(&dashboard)
        );
        press(&mut dashboard, KeyCode::Down);
        assert!(label(&dashboard).contains("(2–16 of 40)"));
        press(&mut dashboard, KeyCode::End);
        assert!(label(&dashboard).contains("(26–40 of 40)"));
        press(&mut dashboard, KeyCode::PageUp);
        assert!(label(&dashboard).contains("(11–25 of 40)"));
        press(&mut dashboard, KeyCode::Home);
        assert!(label(&dashboard).contains("(1–15 of 40)"));
    }

    fn click_at(dashboard: &mut Dashboard, x: i32, y: i32) -> Vec<Effect> {
        dashboard.handle_event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Up(MouseButton::Left),
            column: x as u16,
            row: y as u16,
            modifiers: KeyModifiers::NONE,
        }))
    }

    fn type_text(dashboard: &mut Dashboard, text: &str) {
        for c in text.chars() {
            press(dashboard, KeyCode::Char(c));
        }
    }

    /// Clicks the maximize / minimize icon.
    fn click_icon(dashboard: &mut Dashboard) {
        let (row, columns) = dashboard.layout().icon();
        assert_eq!(click_at(dashboard, columns.start + 1, row), vec![]);
    }

    fn full_screen_groups() -> Vec<ProcessGroup> {
        let mut chrome = group_of("Google Chrome", 2);
        chrome.processes[1].user = "root".into();
        vec![chrome, group_of("zsh", 1), group_of("Code Helper", 3)]
    }

    #[test]
    fn the_icon_fills_the_screen_with_the_process_list_and_back() {
        let mut dashboard = Dashboard::new("parallax", true, (100, 30));
        dashboard.tick(None, None, Some(&full_screen_groups()));
        let text = screen_text(&dashboard, 100, 30);
        assert!(text[16].ends_with("━[□]━┓"), "{}", text[16]);

        click_icon(&mut dashboard);
        let text = screen_text(&dashboard, 100, 30);
        assert!(text[1].starts_with("┏━ Process List ━"), "{}", text[1]);
        assert!(text[1].ends_with("━[_]━┓"), "{}", text[1]);
        assert!(!text.join("\n").contains("CPU Usage"));
        assert!(text[2].contains("Search: type to filter"), "{}", text[2]);
        assert!(text[2].ends_with("3 of 3 ┃"), "{}", text[2]);
        for title in [
            "Command",
            "CPU % ▼",
            "Count",
            "Memory %",
            "Memory ",
            "User",
            "Started",
        ] {
            assert!(text[3].contains(title), "{title}: {}", text[3]);
        }
        let chrome = text.iter().find(|l| l.contains("Google Chrome")).unwrap();
        assert!(chrome.contains("4 MB"), "{chrome}");
        assert!(chrome.contains("alice +1"), "{chrome}");
        assert!(text[29].contains("Esc Back"), "{}", text[29]);
        assert!(text[29].contains("a-z Search"), "{}", text[29]);

        click_icon(&mut dashboard);
        let text = screen_text(&dashboard, 100, 30);
        assert!(text[1].contains("CPU Usage"));
        assert!(text[16].ends_with("━[□]━┓"), "{}", text[16]);
    }

    #[test]
    fn typing_searches_fuzzily_and_esc_clears_then_goes_back() {
        let mut dashboard = Dashboard::new("parallax", true, (100, 30));
        dashboard.tick(None, None, Some(&full_screen_groups()));
        click_icon(&mut dashboard);
        // q types instead of quitting; "gch" matches Google Chrome only.
        type_text(&mut dashboard, "qgch");
        assert!(commands(&dashboard).is_empty());
        press(&mut dashboard, KeyCode::Backspace);
        press(&mut dashboard, KeyCode::Backspace);
        press(&mut dashboard, KeyCode::Backspace);
        press(&mut dashboard, KeyCode::Backspace);
        assert_eq!(commands(&dashboard).len(), 3);
        type_text(&mut dashboard, "HE");
        // "Code Helper" contains "he"; "Google Chrome" only matches loosely.
        assert_eq!(commands(&dashboard), ["Code Helper", "Google Chrome"]);
        assert_eq!(selected(&dashboard), "Code Helper");
        let text = screen_text(&dashboard, 100, 30);
        assert!(text[2].contains("Search: HE_"), "{}", text[2]);
        assert!(text[2].ends_with("2 of 3 ┃"), "{}", text[2]);
        // The list still moves and sorts.
        press(&mut dashboard, KeyCode::Down);
        assert_eq!(selected(&dashboard), "Google Chrome");
        // A refresh keeps the search.
        dashboard.tick(None, None, Some(&full_screen_groups()));
        assert_eq!(commands(&dashboard).len(), 2);

        assert_eq!(press(&mut dashboard, KeyCode::Esc), vec![]);
        assert_eq!(commands(&dashboard).len(), 3);
        assert!(dashboard.full_screen);
        assert_eq!(press(&mut dashboard, KeyCode::Esc), vec![]);
        assert!(!dashboard.full_screen);
        assert_eq!(press(&mut dashboard, KeyCode::Esc), vec![Effect::Quit]);
    }

    #[test]
    fn full_screen_kills_and_shows_details_of_the_matching_row() {
        let mut dashboard = Dashboard::new("parallax", true, (100, 30));
        dashboard.tick(None, None, Some(&full_screen_groups()));
        click_icon(&mut dashboard);
        type_text(&mut dashboard, "z");
        // ⌫ edits the search while it has text, so it never starts ⌫⌫.
        assert_eq!(press(&mut dashboard, KeyCode::Backspace), vec![]);
        assert_eq!(press(&mut dashboard, KeyCode::Backspace), vec![]);
        type_text(&mut dashboard, "zsh");
        assert_eq!(press(&mut dashboard, KeyCode::Delete), vec![]);
        assert_eq!(
            press(&mut dashboard, KeyCode::Delete),
            vec![Effect::Kill(group_of("zsh", 1))]
        );
        press(&mut dashboard, KeyCode::Enter);
        assert!(
            screen_text(&dashboard, 100, 30)
                .join("\n")
                .contains("┌─ zsh ─")
        );
        press(&mut dashboard, KeyCode::Esc);
        assert!(dashboard.details.is_none());
        assert!(dashboard.full_screen, "Esc closed Process Details only");
    }

    fn machine() -> Machine {
        Machine {
            hostname: "host".into(),
            uptime: 90_000,
            cpu_brand: "Apple M1 Pro".into(),
            physical_cores: Some(10),
            threads: 10,
            memory_total: 16 << 30,
            temperatures: (0..40).map(|i| (format!("tdie{i}"), 40.0)).collect(),
            ..Machine::default()
        }
    }

    fn with_overview(cols: u16, rows: u16) -> Dashboard {
        let mut dashboard = Dashboard::new("parallax", true, (cols, rows)).with_overview();
        dashboard.set_machine(machine());
        dashboard.tick(None, None, Some(&listed(&["a", "b"])));
        dashboard
    }

    fn wheel(dashboard: &mut Dashboard, kind: MouseEventKind, column: u16, row: u16) {
        dashboard.handle_event(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }));
    }

    #[test]
    fn the_overview_takes_the_right_half_of_the_cpu_charts_row() {
        let dashboard = with_overview(80, 24);
        let layout = dashboard.layout();
        assert_eq!(layout.cpu_width, 40);
        assert_eq!(layout.overview, Some((40, 1, 40, 12)));
        let text = screen_text(&dashboard, 80, 24);
        assert!(text[1].starts_with("┌─ CPU Usage "), "{}", text[1]);
        assert!(text[1][text[1].char_indices().nth(40).unwrap().0..].starts_with("┌─ Overview ─"));
        assert!(text[1].ends_with("[□]─┐"), "{}", text[1]);
        assert!(
            text[2].ends_with("│ Uptime    1d 01:00                   │"),
            "{}",
            text[2]
        );
        assert!(text[7].contains(" Processes 2 "), "{}", text[7]);
    }

    #[test]
    fn a_small_screen_or_no_overview_is_vtops_layout() {
        assert_eq!(with_overview(63, 24).layout().overview, None);
        assert_eq!(with_overview(80, 11).layout().overview, None);
        assert_eq!(
            with_overview(64, 12).layout().overview,
            Some((32, 1, 32, 6))
        );
        let plain = Dashboard::new("parallax", true, (80, 24));
        assert_eq!(plain.layout(), Layout::new(80, 24));
    }

    /// Focuses the Overview by clicking inside it.
    fn focus_overview(dashboard: &mut Dashboard) {
        click(dashboard, 50, 5);
        assert_eq!(dashboard.focus, Panel::Overview);
    }

    #[test]
    fn enter_or_space_fill_the_screen_with_the_focused_overview() {
        for open in [KeyCode::Enter, KeyCode::Char(' ')] {
            let mut dashboard = with_overview(80, 24);
            focus_overview(&mut dashboard);
            press(&mut dashboard, open);
            assert!(dashboard.overview_full, "{open:?}");
            let text = screen_text(&dashboard, 80, 24);
            assert!(text[1].starts_with("┏━ Overview ━"), "{}", text[1]);
            assert!(text[1].ends_with("[_]━┓"), "{}", text[1]);
            assert!(text[2].starts_with("┃ System"), "{}", text[2]);
            assert!(text[23].starts_with("  Esc Back"), "{}", text[23]);
            assert!(!text.iter().any(|l| l.contains("Process List")));
            for close in [KeyCode::Esc, KeyCode::Enter, KeyCode::Char(' ')] {
                assert_eq!(press(&mut dashboard, close), vec![]);
                assert!(!dashboard.overview_full, "{close:?} goes back");
                press(&mut dashboard, open);
            }
        }
    }

    #[test]
    fn the_full_screen_overview_keeps_the_process_list_out_of_reach() {
        let mut dashboard = with_overview(80, 24);
        focus_overview(&mut dashboard);
        press(&mut dashboard, KeyCode::Char(' '));
        for code in [
            KeyCode::Backspace,
            KeyCode::Backspace,
            KeyCode::Char('['),
            KeyCode::Char('|'),
            KeyCode::Tab,
            KeyCode::Left,
        ] {
            assert_eq!(press(&mut dashboard, code), vec![]);
        }
        assert!(dashboard.details.is_none() && !dashboard.paused);
        assert!(dashboard.overview_full && dashboard.focus == Panel::Overview);
        press(&mut dashboard, KeyCode::Char('?'));
        assert!(dashboard.help);
        press(&mut dashboard, KeyCode::Esc);
        assert!(!dashboard.help && dashboard.overview_full);
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('q')),
            vec![Effect::Quit]
        );
    }

    #[test]
    fn tab_and_arrows_do_not_change_panel_in_full_screen() {
        let mut dashboard = with_overview(80, 24);
        press(&mut dashboard, KeyCode::Char(' '));
        assert!(dashboard.full_screen);
        for code in [KeyCode::Tab, KeyCode::BackTab, KeyCode::Left] {
            press(&mut dashboard, code);
            assert!(dashboard.full_screen && !dashboard.overview_full);
            assert_eq!(dashboard.focus, Panel::ProcessList);
        }
        // The Overview's icon is not on screen.
        click(&mut dashboard, 77, 1);
        assert!(!dashboard.overview_full);
    }

    #[test]
    fn the_wheel_and_arrows_scroll_the_overview_within_its_lines() {
        let mut dashboard = with_overview(80, 24);
        wheel(&mut dashboard, MouseEventKind::ScrollDown, 50, 5);
        assert_eq!(dashboard.overview_scroll, 0); // 7 lines fit in 10 rows
        wheel(&mut dashboard, MouseEventKind::ScrollDown, 10, 5);
        assert_eq!(dashboard.overview_scroll, 0); // over the CPU Chart
        assert_eq!(
            dashboard.focus,
            Panel::ProcessList,
            "the wheel does not focus"
        );
        focus_overview(&mut dashboard);
        press(&mut dashboard, KeyCode::Enter);
        press(&mut dashboard, KeyCode::Down);
        assert_eq!(dashboard.overview_scroll, 1);
        let text = screen_text(&dashboard, 80, 24);
        assert!(text[2].ends_with("▲"), "{}", text[2]);
        assert!(text[21].ends_with("▼"), "{}", text[21]);
        press(&mut dashboard, KeyCode::End);
        let end = dashboard.overview_scroll;
        let text = screen_text(&dashboard, 80, 24);
        assert!(text[21].ends_with("┃"), "{}", text[21]);
        press(&mut dashboard, KeyCode::Down);
        assert_eq!(dashboard.overview_scroll, end);
        wheel(&mut dashboard, MouseEventKind::ScrollUp, 10, 5);
        assert_eq!(dashboard.overview_scroll, end - 1);
        press(&mut dashboard, KeyCode::Home);
        assert_eq!(dashboard.overview_scroll, 0);
    }

    #[test]
    fn tab_and_shift_tab_cycle_the_focus_skipping_a_hidden_overview() {
        let mut dashboard = with_overview(80, 24);
        let mut order = Vec::new();
        for _ in 0..4 {
            press(&mut dashboard, KeyCode::Tab);
            order.push(dashboard.focus);
        }
        assert_eq!(
            order,
            [
                Panel::Cpu,
                Panel::Overview,
                Panel::Memory,
                Panel::ProcessList
            ]
        );
        press(&mut dashboard, KeyCode::BackTab);
        assert_eq!(dashboard.focus, Panel::Memory);
        let mut plain = Dashboard::new("parallax", true, (80, 24));
        press(&mut plain, KeyCode::Tab);
        press(&mut plain, KeyCode::Tab);
        assert_eq!(plain.focus, Panel::Memory);
        let mut small = with_overview(60, 20);
        press(&mut small, KeyCode::BackTab);
        press(&mut small, KeyCode::BackTab);
        assert_eq!(small.focus, Panel::Cpu);
    }

    #[test]
    fn unused_arrows_move_the_focus_to_the_panel_beside() {
        let mut dashboard = with_overview(80, 24);
        let mut go = |code| {
            press(&mut dashboard, code);
            dashboard.focus
        };
        assert_eq!(go(KeyCode::Right), Panel::ProcessList, "an edge");
        assert_eq!(go(KeyCode::Left), Panel::Memory);
        assert_eq!(go(KeyCode::Left), Panel::Memory, "an edge");
        assert_eq!(go(KeyCode::Right), Panel::ProcessList);
        assert_eq!(go(KeyCode::Left), Panel::Memory);
        assert_eq!(go(KeyCode::Up), Panel::Cpu);
        assert_eq!(go(KeyCode::Right), Panel::Overview);
        // Every line of the Overview fits: ↑ is at an edge, ↓ goes down.
        assert_eq!(go(KeyCode::Up), Panel::Overview, "an edge");
        assert_eq!(go(KeyCode::Down), Panel::ProcessList);
        assert_eq!(go(KeyCode::Left), Panel::Memory);
        assert_eq!(go(KeyCode::Up), Panel::Cpu);
        assert_eq!(go(KeyCode::Right), Panel::Overview);
        assert_eq!(go(KeyCode::Left), Panel::Cpu);
        assert_eq!(go(KeyCode::Down), Panel::Memory);
        // Without the Overview the CPU Chart is the whole top row.
        let mut plain = Dashboard::new("parallax", true, (80, 24));
        press(&mut plain, KeyCode::Left);
        press(&mut plain, KeyCode::Up);
        assert_eq!(plain.focus, Panel::Cpu);
        press(&mut plain, KeyCode::Right);
        assert_eq!(plain.focus, Panel::Cpu);
    }

    #[test]
    fn arrows_move_the_focus_once_they_reach_an_edge() {
        // At 64x12 the Overview has 4 rows for its 7 lines.
        let mut dashboard = with_overview(64, 12);
        click(&mut dashboard, 40, 3);
        assert_eq!(dashboard.focus, Panel::Overview);
        press(&mut dashboard, KeyCode::Up);
        assert_eq!(dashboard.focus, Panel::Overview, "nothing above");
        let end = dashboard.overview_max_scroll();
        for _ in 0..end {
            press(&mut dashboard, KeyCode::Down);
        }
        assert_eq!(dashboard.focus, Panel::Overview, "↓ scrolls to the end");
        assert_eq!(dashboard.overview_scroll, end);
        press(&mut dashboard, KeyCode::Down);
        assert_eq!(dashboard.focus, Panel::ProcessList, "then moves down");
        // The Process List: ↓ at the last row has nowhere to go, ↑ at the
        // first row goes up to the Overview.
        press(&mut dashboard, KeyCode::Down);
        assert_eq!(dashboard.list.selected(), 1);
        press(&mut dashboard, KeyCode::Down);
        assert_eq!(
            (dashboard.focus, dashboard.list.selected()),
            (Panel::ProcessList, 1)
        );
        press(&mut dashboard, KeyCode::Up);
        assert_eq!(
            (dashboard.focus, dashboard.list.selected()),
            (Panel::ProcessList, 0)
        );
        press(&mut dashboard, KeyCode::Up);
        assert_eq!(dashboard.focus, Panel::Overview);
        // Without the Overview, ↑ goes up to the CPU Chart. Not in Full
        // Screen, where only one Panel is on screen.
        let mut plain = Dashboard::new("parallax", true, (80, 24));
        press(&mut plain, KeyCode::Up);
        assert_eq!(plain.focus, Panel::Cpu);
        let mut full = with_overview(80, 24);
        press(&mut full, KeyCode::Char(' '));
        press(&mut full, KeyCode::Up);
        assert!(full.full_screen && full.focus == Panel::ProcessList);
    }

    #[test]
    fn process_list_keys_only_act_on_the_focused_process_list() {
        let mut dashboard = with_overview(80, 24);
        press(&mut dashboard, KeyCode::Tab); // the CPU Chart
        for code in [
            KeyCode::Backspace,
            KeyCode::Backspace,
            KeyCode::Delete,
            KeyCode::Delete,
            KeyCode::Enter,
            KeyCode::Char(' '),
            KeyCode::Char('|'),
            KeyCode::Char(']'),
            KeyCode::Char('b'),
            KeyCode::End,
        ] {
            assert_eq!(press(&mut dashboard, code), vec![], "{code:?}");
        }
        assert!(dashboard.details.is_none() && !dashboard.paused && !dashboard.full_screen);
        assert_eq!(dashboard.list.selected(), 0);
        assert_eq!(dashboard.sort, SortOrder::CPU);
        // Keys of every Panel still work.
        press(&mut dashboard, KeyCode::Char('?'));
        assert!(dashboard.help);
        press(&mut dashboard, KeyCode::Esc);
        press(&mut dashboard, KeyCode::Char('.'));
        assert!(dashboard.about);
        press(&mut dashboard, KeyCode::Esc);
        press(&mut dashboard, KeyCode::Char('\\'));
        assert!(dashboard.picker.is_some());
        press(&mut dashboard, KeyCode::Esc);
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('q')),
            vec![Effect::Quit]
        );
    }

    #[test]
    fn each_chart_zooms_on_its_own_and_saves_its_zoom_level() {
        let mut dashboard = with_overview(80, 24);
        // `+` does nothing outside a chart.
        assert_eq!(press(&mut dashboard, KeyCode::Char('+')), vec![]);
        press(&mut dashboard, KeyCode::Tab); // the CPU Chart
        let mut zoomed = ZoomLevel::default();
        zoomed.zoom_in();
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('+')),
            vec![Effect::SaveZoom(Panel::Cpu, zoomed)]
        );
        assert_eq!(
            (dashboard.cpu_zoom, dashboard.memory_zoom),
            (zoomed, ZoomLevel::default())
        );
        press(&mut dashboard, KeyCode::Down); // the Memory Chart
        let mut out = ZoomLevel::default();
        out.zoom_out();
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('-')),
            vec![Effect::SaveZoom(Panel::Memory, out)]
        );
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('0')),
            vec![Effect::SaveZoom(Panel::Memory, ZoomLevel::default())]
        );
        // Nothing changes, nothing is saved.
        assert_eq!(press(&mut dashboard, KeyCode::Char('0')), vec![]);
        for _ in 0..3 {
            press(&mut dashboard, KeyCode::Char('='));
        }
        assert_eq!(
            press(&mut dashboard, KeyCode::Char('+')),
            vec![],
            "at 8 already"
        );
        assert_eq!(dashboard.cpu_zoom, zoomed);
    }

    #[test]
    fn space_fills_the_screen_with_the_process_list_and_takes_no_search_spaces() {
        let mut dashboard = with_overview(100, 30);
        dashboard.tick(None, None, Some(&full_screen_groups()));
        press(&mut dashboard, KeyCode::Char(' '));
        assert!(dashboard.full_screen);
        type_text(&mut dashboard, "go");
        assert_eq!(dashboard.query, "go");
        press(&mut dashboard, KeyCode::Char(' '));
        assert!(!dashboard.full_screen, "Space goes back");
        assert_eq!(dashboard.query, "");
    }

    #[test]
    fn a_click_focuses_the_panel_under_it() {
        let mut dashboard = with_overview(80, 24);
        for ((x, y), panel) in [
            ((10, 5), Panel::Cpu),
            ((50, 5), Panel::Overview),
            ((10, 18), Panel::Memory),
            ((60, 18), Panel::ProcessList),
        ] {
            click(&mut dashboard, x, y);
            assert_eq!(dashboard.focus, panel, "({x}, {y})");
        }
        // The Overview's icon focuses it as it opens it.
        click(&mut dashboard, 77, 1);
        assert!(dashboard.overview_full && dashboard.focus == Panel::Overview);
        // Without the mouse, clicks focus nothing.
        let mut dashboard = Dashboard::new("parallax", false, (80, 24));
        click(&mut dashboard, 10, 5);
        assert_eq!(dashboard.focus, Panel::ProcessList);
    }

    #[test]
    fn a_hidden_focused_overview_gives_the_focus_to_the_cpu_chart() {
        let mut dashboard = with_overview(80, 24);
        focus_overview(&mut dashboard);
        dashboard.handle_event(Event::Resize(60, 20));
        assert_eq!(dashboard.focus, Panel::Cpu);
        dashboard.handle_event(Event::Resize(80, 24));
        assert_eq!(dashboard.focus, Panel::Cpu);
    }

    #[test]
    fn the_focused_panel_has_a_heavy_border_and_the_footer_its_keys() {
        let mut dashboard = with_overview(80, 24);
        press(&mut dashboard, KeyCode::Tab);
        let text = screen_text(&dashboard, 80, 24);
        assert!(text[1].starts_with("┏━ CPU Usage ━"), "{}", text[1]);
        assert!(text[13].starts_with("┌─ Memory Usage ─"), "{}", text[13]);
        assert!(
            text[23].starts_with("  -+ Zoom  0 Reset  ←↕→ Move"),
            "{}",
            text[23]
        );
        let screen = render(&dashboard.model("host", [0.0; 3], (0, 0, 0)), 80, 24);
        let theme = Theme::by_name("parallax").unwrap();
        assert_eq!(screen.get(0, 1).unwrap().0.fg, theme.chart);
        assert_eq!(screen.get(0, 13).unwrap().0.fg, theme.chart_border);
        assert!(screen.get(3, 1).unwrap().0.bold, "the label is bold");
        press(&mut dashboard, KeyCode::Tab);
        let text = screen_text(&dashboard, 80, 24);
        assert!(
            text[23].starts_with("  ←↕→ Move  Space Full"),
            "{}",
            text[23]
        );
    }

    #[test]
    fn the_footer_shows_the_url_only_when_it_fits() {
        let dashboard = Dashboard::new("parallax", true, (80, 24));
        let footer = screen_text(&dashboard, 80, 24)[23].clone();
        assert!(footer.contains("? Help"), "{footer}");
        assert!(!footer.contains("github"), "{footer}");
        let dashboard = Dashboard::new("parallax", true, (112, 24));
        assert!(!screen_text(&dashboard, 112, 24)[23].contains("github"));
        let dashboard = Dashboard::new("parallax", true, (113, 24));
        let footer = screen_text(&dashboard, 113, 24)[23].clone();
        assert!(footer.ends_with(ui::PROJECT_URL), "{footer:?}");
    }

    #[test]
    fn pause_does_not_freeze_the_overview() {
        let mut dashboard = with_overview(80, 24);
        press(&mut dashboard, KeyCode::Char('|'));
        dashboard.tick(None, None, Some(&listed(&["a", "b", "c"])));
        assert_eq!(dashboard.overview_view().unwrap().processes, 3);
        assert_eq!(dashboard.all_groups.len(), 2);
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
                processes: Vec::new(),
                cpu: 0.0,
                memory: 0.0,
            })
            .collect()
    }

    /// vtop2's keys for a vtop key the fixtures press (ADR 0009), from and
    /// back to the Process List as the Focused Panel (ADR 0013).
    fn keys(vtop: &str) -> Vec<KeyEvent> {
        let plain = |code| KeyEvent::new(code, KeyModifiers::NONE);
        // vtop zoomed both charts; vtop2 zooms the focused one. Tab goes
        // from the Process List to the CPU Chart, the Memory Chart and back.
        let zoom = |key| {
            [KeyCode::Tab, key, KeyCode::Tab, key, KeyCode::Tab]
                .into_iter()
                .map(plain)
                .collect()
        };
        let one = match vtop {
            "up" | "k" => plain(KeyCode::Up),
            "down" | "j" => plain(KeyCode::Down),
            "g" => plain(KeyCode::Home),
            "G" => plain(KeyCode::End),
            // vtop zoomed in with h / ← and out with l / →.
            "left" | "h" => return zoom(KeyCode::Char('+')),
            "right" | "l" => return zoom(KeyCode::Char('-')),
            "c" => plain(KeyCode::Char('[')),
            "m" => plain(KeyCode::Char(']')),
            ctrl if ctrl.starts_with("C-") => KeyEvent::new(
                KeyCode::Char(ctrl.chars().nth(2).unwrap()),
                KeyModifiers::CONTROL,
            ),
            other => panic!("no vtop2 equivalent for vtop key {other:?}"),
        };
        vec![one]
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
        let mut sort = SortOrder::CPU;
        let mut dashboard = Dashboard::new(fixture["theme"].as_str().unwrap(), true, size);
        let sample = |key: &str, tick: usize| fixture[key][tick - 1].as_u64().map(|v| v as u8);
        let steps = fixture["steps"].as_array().unwrap();
        let snapshots = fixture["snapshots"].as_array().unwrap();
        for tick in 1..=fixture["ticks"].as_u64().unwrap() as usize {
            let shown = if sort == SortOrder::MEMORY {
                &by_memory
            } else {
                &by_cpu
            };
            dashboard.tick(sample("cpu", tick), sample("memory", tick), Some(shown));
            if let Some(snapshot) = snapshots.iter().find(|s| s["tick"] == tick) {
                let mut model = dashboard.model(
                    fixture["hostname"].as_str().unwrap(),
                    [load[0], load[1], load[2]],
                    (clock[0], clock[1], clock[2]),
                );
                // vtop drew every border alike (ADR 0013).
                model.show_focus = false;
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
                    events.extend(keys(name.as_str().unwrap()).into_iter().map(Event::Key));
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
                    // vtop's ↑ did nothing at the first row; vtop2's moves
                    // the focus out of the Process List (ADR 0013).
                    let up = Event::Key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
                    if event == up && dashboard.list.selected() == 0 {
                        continue;
                    }
                    for effect in dashboard.handle_event(event) {
                        match effect {
                            Effect::Sort(order) => {
                                assert_ne!(order, sort, "only changes are sent");
                                sort = order;
                                select_first = true;
                            }
                            Effect::SaveZoom(..) => {}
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

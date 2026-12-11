//! The screen: Header, CPU Chart, Memory Chart, Process List and Footer,
//! built the way vtop's app.js built its blessed widgets: same geometry, same
//! content, same drawing order.

use crate::about;
use crate::blessed::{Align, Attr, Element, Screen};
use crate::chart::{self, History, ZoomLevel};
use crate::colour::TermColour;
use crate::details;
use crate::help;
use crate::notice::{self, Notice};
use crate::picker;
use crate::sensors::{ProcessGroup, SortColumn, SortOrder};
use crate::table::{self, Table};
use crate::theme::{self as themes, Theme};

/// The project URL shown in the Footer.
pub const PROJECT_URL: &str = "https://github.com/voquanghoa/vtop2";

/// The Footer's key bindings, most important first (vtop2's own keys,
/// docs/adr/0009-own-key-bindings.md).
const FOOTER_KEYS: [(&str, &str); 8] = [
    ("⌫⌫", "Kill"),
    ("↑↓", "Move"),
    ("[", "CPU"),
    ("]", "Mem"),
    ("|", "Pause"),
    ("\\", "Theme"),
    ("?", "Help"),
    (".", "About"),
];

/// The Footer's key bindings while the Process List fills the screen.
const FULL_SCREEN_KEYS: [(&str, &str); 8] = [
    ("Esc", "Back"),
    ("a-z", "Search"),
    ("⌫⌫", "Kill"),
    ("↑↓", "Move"),
    ("Enter", "Details"),
    ("[", "CPU"),
    ("]", "Mem"),
    ("|", "Pause"),
];

/// Shown after the Process List's label while it is paused.
pub const PAUSED_ICON: &str = "❚❚";

/// On the Process List's top border, at the right: fill the screen with it,
/// or go back.
pub const MAXIMIZE_ICON: &str = "[□]";
pub const MINIMIZE_ICON: &str = "[_]";

/// The full screen Process List's extra columns, after vtop's four, with
/// their minimum widths.
pub const FULL_SCREEN_COLUMNS: [(&str, usize); 3] = [("Memory", 7), ("User", 12), ("Started", 6)];

/// Everything the screen shows.
pub struct ScreenModel<'a> {
    pub theme: &'a Theme,
    pub hostname: &'a str,
    pub load_average: [f64; 3],
    /// Local wall-clock time: hours, minutes, seconds.
    pub clock: (u32, u32, u32),
    pub cpu: &'a History,
    pub memory: &'a History,
    pub zoom: ZoomLevel,
    /// Process List rows: Command, CPU %, Count, Memory %, and in full
    /// screen the [`FULL_SCREEN_COLUMNS`].
    pub rows: &'a [Vec<String>],
    /// Index of the selected row.
    pub selected: usize,
    /// Index of the first visible row.
    pub scroll: usize,
    /// The Theme Picker popup, while it is open.
    pub picker: Option<PickerView>,
    /// The column and direction the Process List is sorted by.
    pub sort: SortOrder,
    /// The Process List is frozen.
    pub paused: bool,
    /// The help popup is open.
    pub help: bool,
    /// The About popup is open.
    pub about: bool,
    /// Process Details, while open.
    pub details: Option<DetailsView<'a>>,
    /// The Process List fills the screen, filtered by this search.
    pub full_screen: Option<SearchView<'a>>,
    /// The Update Notice, which takes the project URL's place, and for how
    /// many milliseconds it has been shown.
    pub notice: Option<(&'a Notice, u64)>,
}

/// The full screen Process List's search: the query, and how many Process
/// Groups match it out of how many.
#[derive(Debug, Clone, Copy)]
pub struct SearchView<'a> {
    pub query: &'a str,
    pub shown: usize,
    pub total: usize,
}

/// Process Details: the group's name, the group itself while it still
/// exists, and the first process row shown.
#[derive(Debug, Clone, Copy)]
pub struct DetailsView<'a> {
    pub command: &'a str,
    pub group: Option<&'a ProcessGroup>,
    pub scroll: usize,
}

/// The Theme Picker's list: which theme is selected, which is shown first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickerView {
    pub selected: usize,
    pub scroll: usize,
}

/// Where each panel sits, in vtop's arithmetic (blessed floors percentages).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub cols: i32,
    pub rows: i32,
    /// Height of the CPU Chart box.
    pub graph_height: i32,
    /// Width of the Memory Chart box.
    pub memory_width: i32,
    /// Height of the Memory Chart and Process List boxes.
    pub bottom_height: i32,
    pub process_left: i32,
    pub process_width: i32,
    /// Rows above the column header inside the Process List: the search
    /// line in full screen.
    pub search_rows: i32,
    pub full_screen: bool,
}

impl Layout {
    pub fn new(cols: u16, rows: u16) -> Self {
        let (cols, rows) = (i32::from(cols), i32::from(rows));
        let graph_height = rows / 2;
        let memory_width = cols / 2;
        Layout {
            cols,
            rows,
            graph_height,
            memory_width,
            bottom_height: graph_height - 2,
            process_left: cols / 2,
            process_width: cols - memory_width,
            search_rows: 0,
            full_screen: false,
        }
    }

    /// The Process List alone between the Header and the Footer, with a
    /// search line above its column header.
    pub fn full_screen(cols: u16, rows: u16) -> Self {
        let (cols, rows) = (i32::from(cols), i32::from(rows));
        Layout {
            cols,
            rows,
            graph_height: 0,
            memory_width: 0,
            bottom_height: (rows - 2).max(0),
            process_left: 0,
            process_width: cols,
            search_rows: 1,
            full_screen: true,
        }
    }

    pub fn for_mode(cols: u16, rows: u16, full_screen: bool) -> Self {
        if full_screen {
            Self::full_screen(cols, rows)
        } else {
            Self::new(cols, rows)
        }
    }

    /// The maximize / minimize icon: its row and columns.
    pub fn icon(&self) -> (i32, std::ops::Range<i32>) {
        let right = self.process_left + self.process_width - 2;
        let width = MAXIMIZE_ICON.chars().count() as i32;
        (self.graph_height + 1, right - width..right)
    }

    /// Rows the Process List can show at once.
    pub fn list_height(&self) -> usize {
        (self.bottom_height - 3 - self.search_rows).max(0) as usize
    }

    /// The Process List's rows on screen: left, top, width, height.
    pub fn list_area(&self) -> (i32, i32, i32, i32) {
        (
            self.process_left + 1,
            self.graph_height + 3 + self.search_rows,
            self.process_width - 2,
            self.list_height() as i32,
        )
    }

    /// Characters per Process List row.
    pub fn table_width(&self) -> usize {
        (self.process_width - 3).max(0) as usize
    }

    fn cpu_canvas(&self) -> (usize, usize) {
        canvas_size(self.cols, self.graph_height)
    }

    fn memory_canvas(&self) -> (usize, usize) {
        canvas_size(self.memory_width, self.bottom_height)
    }
}

/// vtop's canvas size for a bordered chart box: `(w - 3) * 2` by `(h - 2) * 4`.
fn canvas_size(width: i32, height: i32) -> (usize, usize) {
    (
        ((width - 3) * 2).max(0) as usize,
        ((height - 2) * 4).max(0) as usize,
    )
}

/// The Process List text for the current layout.
pub fn process_table(layout: &Layout, rows: &[Vec<String>], sort: SortOrder) -> Table {
    let mut titles = column_titles(sort);
    let mut min_widths = vec![0; titles.len()];
    if layout.full_screen {
        for (title, min) in FULL_SCREEN_COLUMNS {
            titles.push(title.to_owned());
            min_widths.push(min);
        }
    }
    table::draw_table(rows, layout.table_width(), &titles, &min_widths)
}

/// vtop's column names, with an arrow on the one the list is sorted by.
pub fn column_titles(sort: SortOrder) -> Vec<String> {
    let mut titles: Vec<String> = table::COLUMNS.map(String::from).into();
    let column = SortColumn::ALL
        .iter()
        .position(|c| *c == sort.column)
        .expect("every column is listed");
    titles[column].push_str(if sort.descending { " ▼" } else { " ▲" });
    titles
}

/// The column under a click `x` characters into the Process List's header.
pub fn header_column(layout: &Layout, sort: SortOrder, x: i32) -> Option<SortColumn> {
    let x = usize::try_from(x).ok()?;
    let table = process_table(layout, &[], sort);
    let index = table.spans.iter().position(|span| span.contains(&x))?;
    SortColumn::ALL.get(index).copied()
}

fn footer_keys(full_screen: bool) -> &'static [(&'static str, &'static str)] {
    if full_screen {
        &FULL_SCREEN_KEYS
    } else {
        &FOOTER_KEYS
    }
}

/// Where the Update Notice is drawn: its row, columns and text.
pub fn notice_area(layout: &Layout, notice: &Notice) -> (i32, std::ops::Range<i32>, String) {
    // Each binding is two spaces, the key, a space and the action.
    let keys_width: usize = footer_keys(layout.full_screen)
        .iter()
        .map(|(key, action)| key.chars().count() + action.chars().count() + 3)
        .sum();
    let (x, text) = notice.place(layout.cols, keys_width as i32);
    let end = x + text.chars().count() as i32;
    (layout.rows - 1, x..end, text)
}

fn render_notice(screen: &mut Screen, theme: &Theme, layout: &Layout, notice: &Notice, ms: u64) {
    let (row, columns, text) = notice_area(layout, notice);
    let len = text.chars().count();
    for (i, (x, ch)) in columns.zip(text.chars()).enumerate() {
        let level = if notice.skipped {
            0
        } else {
            notice::glow(i, len, ms)
        };
        // The chart colour: unlike the title colour, every theme shows it.
        let attr = Attr {
            bold: !notice.skipped,
            ..Attr::fg(notice::lit(theme.chart, level))
        };
        screen.set(x, row, attr, ch);
    }
}

pub fn render(model: &ScreenModel, cols: u16, rows: u16) -> Screen {
    let layout = Layout::for_mode(cols, rows, model.full_screen.is_some());
    let theme = model.theme;
    let mut screen = Screen::new(cols, rows);
    let border = |c: TermColour| Some(Attr::fg(c));

    // Header: vtop appended the title, then the clock, then the load average.
    let title = format!(" vtop2 for {} ", model.hostname);
    Element {
        left: 0,
        top: 0,
        width: title.chars().count() as i32,
        height: 1,
        style: Attr::fg(theme.title),
        content: format!(
            " {{bold}}vtop2{{/bold}}{{white-fg}} for {} ",
            model.hostname
        ),
        ..Element::default()
    }
    .render(&mut screen);
    let (h, m, s) = model.clock;
    Element {
        left: layout.cols - 9,
        top: 0,
        width: 9,
        height: 1,
        align: Align::Right,
        content: format!("{h:02}:{m:02}:{s:02} "),
        ..Element::default()
    }
    .render(&mut screen);
    let [one, five, fifteen] = model.load_average.map(|v| to_fixed(v, 2));
    Element {
        // Math.floor(cols / 2 - 28 / 2)
        left: (f64::from(layout.cols) / 2.0 - 14.0).floor() as i32,
        top: 0,
        height: 1,
        shrink: true,
        align: Align::Center,
        content: format!("Load Average: {one} {five} {fifteen}"),
        ..Element::default()
    }
    .render(&mut screen);

    // Footer.
    let mut footer = String::new();
    for (key, action) in footer_keys(layout.full_screen) {
        footer.push_str(&format!(
            "  {{white-bg}}{{black-fg}}{key}{{/black-fg}}{{/white-bg}} {action}"
        ));
    }
    if model.notice.is_none() {
        footer.push_str("{|}");
        footer.push_str(PROJECT_URL);
    }
    Element {
        left: 0,
        top: layout.rows - 1,
        width: layout.cols,
        height: 1,
        style: Attr::fg(theme.footer),
        content: footer,
        ..Element::default()
    }
    .render(&mut screen);
    if let Some((notice, shown_ms)) = model.notice {
        render_notice(&mut screen, theme, &layout, notice, shown_ms);
    }

    if !layout.full_screen {
        render_charts(&mut screen, model, &layout);
    }

    let table = process_table(&layout, model.rows, model.sort);
    let processes = Element {
        left: layout.process_left,
        top: layout.graph_height + 1,
        width: layout.process_width,
        height: layout.bottom_height,
        style: Attr::fg(theme.table),
        border: border(theme.table_border),
        content: match model.full_screen {
            Some(search) => format!("{}{}", search_line(search), table.title),
            None => table.title.clone(),
        },
        ..Element::default()
    };
    processes.render(&mut screen);

    // The list sits under the header row, inside the border.
    let list = Element {
        left: processes.left + 1,
        top: processes.top + 2 + layout.search_rows,
        width: layout.process_width - 2,
        height: layout.list_height() as i32,
        ..Element::default()
    };
    list.render(&mut screen);
    for (i, line) in table.body.iter().enumerate().skip(model.scroll) {
        let row = (i - model.scroll) as i32;
        if row >= list.height {
            break;
        }
        let (fg, bg) = if i == model.selected {
            (theme.selected_fg, theme.selected_bg)
        } else {
            (theme.item_fg, theme.item_bg)
        };
        Element {
            left: list.left,
            top: list.top + row,
            width: list.width,
            height: 1,
            style: Attr {
                bold: false,
                fg,
                bg,
            },
            content: line.clone(),
            ..Element::default()
        }
        .render(&mut screen);
    }
    if model.paused {
        processes
            .label(&format!(" Process List {PAUSED_ICON} "))
            .render(&mut screen);
    } else {
        processes.label(" Process List ").render(&mut screen);
    }
    let (icon_row, icon_columns) = layout.icon();
    Element {
        left: icon_columns.start,
        top: icon_row,
        width: icon_columns.end - icon_columns.start,
        height: 1,
        content: if layout.full_screen {
            MINIMIZE_ICON
        } else {
            MAXIMIZE_ICON
        }
        .to_owned(),
        ..Element::default()
    }
    .render(&mut screen);

    if let Some(view) = model.picker {
        render_picker(&mut screen, theme, view, cols, rows);
    }
    if let Some(view) = model.details {
        render_details(&mut screen, theme, view, cols, rows);
    }
    if model.help {
        render_help(&mut screen, theme, cols, rows);
    }
    if model.about {
        render_about(&mut screen, theme, cols, rows);
    }
    screen
}

/// The search line above the full screen Process List's header.
fn search_line(search: SearchView) -> String {
    let hint = if search.query.is_empty() {
        "{bold}Search:{/bold} type to filter".to_owned()
    } else {
        // The query never holds `{` or `}`, so it cannot form a tag.
        format!("{{bold}}Search:{{/bold}} {}_", search.query)
    };
    format!(" {hint}{{|}}{} of {} \n", search.shown, search.total)
}

fn render_charts(screen: &mut Screen, model: &ScreenModel, layout: &Layout) {
    let theme = model.theme;
    let border = |c: TermColour| Some(Attr::fg(c));
    // Memory Chart, then CPU Chart, then Process List: the order vtop's
    // re-appends left them in.
    let (w, h) = layout.memory_canvas();
    let memory = Element {
        left: 0,
        top: layout.graph_height + 1,
        width: layout.memory_width,
        height: layout.bottom_height,
        style: Attr::fg(theme.chart),
        border: border(theme.chart_border),
        content: chart_content(model.memory, model.zoom, w, h),
        ..Element::default()
    };
    memory.render(screen);
    memory.label(" Memory Usage ").render(screen);

    let (w, h) = layout.cpu_canvas();
    let cpu = Element {
        left: 0,
        top: 1,
        width: layout.cols,
        height: layout.graph_height,
        style: Attr::fg(theme.chart),
        border: border(theme.chart_border),
        content: chart_content(model.cpu, model.zoom, w, h),
        ..Element::default()
    };
    cpu.render(screen);
    cpu.label(" CPU Usage ").render(screen);
}

/// Process Details, on top of everything, in the Process List's colours.
fn render_details(screen: &mut Screen, theme: &Theme, view: DetailsView, cols: u16, rows: u16) {
    let count = view.group.map_or(0, |g| g.processes.len());
    let (left, top, width, height) = details::area(cols, rows, count);
    let popup = Element {
        left,
        top,
        width,
        height,
        style: Attr::fg(theme.table),
        border: Some(Attr::fg(theme.table_border)),
        ..Element::default()
    };
    popup.render(screen);
    let inner = (width - 4).max(0) as usize;
    let line = |screen: &mut Screen, y: i32, content: String, style: Attr| {
        if y < top + height - 1 {
            Element {
                left: left + 2,
                top: y,
                width: inner as i32,
                height: 1,
                style,
                content,
                ..Element::default()
            }
            .render(screen);
        }
    };
    let text = Attr::fg(theme.table);
    match view.group {
        Some(group) => {
            let bytes: u64 = group.processes.iter().map(|p| p.memory_bytes).sum();
            let plural = if group.count == 1 { "" } else { "es" };
            line(
                screen,
                top + 1,
                format!(
                    "{{bold}}{}{{/bold}} process{plural}   CPU {{bold}}{}%{{/bold}}   Memory {{bold}}{}%{{/bold}} ({})",
                    group.count,
                    group.cpu_percent,
                    group.memory_percent,
                    details::bytes(bytes)
                ),
                text,
            );
            line(
                screen,
                top + 3,
                format!("{{bold}}{}{{/bold}}", details::header(inner)),
                text,
            );
            let mut processes: Vec<_> = group.processes.iter().collect();
            processes.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(a.pid.cmp(&b.pid)));
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let visible = details::visible_rows(cols, rows, count);
            for (row, process) in processes.iter().skip(view.scroll).take(visible).enumerate() {
                line(
                    screen,
                    details::first_row(cols, rows, count) + row as i32,
                    details::row(process, now, inner),
                    Attr {
                        bold: false,
                        fg: theme.item_fg,
                        bg: theme.item_bg,
                    },
                );
            }
        }
        None => line(
            screen,
            top + 1,
            "This process group is no longer running.".to_owned(),
            text,
        ),
    }
    let (y, kill, close) = details::buttons(cols, rows, count);
    for (button, span) in [(details::KILL, kill), (details::CLOSE, close)] {
        if view.group.is_none() && button == details::KILL {
            continue;
        }
        Element {
            left: span.start,
            top: y,
            width: span.end - span.start,
            height: 1,
            style: text,
            content: chip(button),
            ..Element::default()
        }
        .render(screen);
    }
    let shown = view
        .group
        .map_or(0, |_| details::visible_rows(cols, rows, count));
    let label = if count > shown {
        format!(
            " {} ({}–{} of {count}) ",
            view.command,
            view.scroll + 1,
            (view.scroll + shown).min(count)
        )
    } else {
        format!(" {} ", view.command)
    };
    popup.label(&label).render(screen);
}

/// A Footer-style button: the key in a chip, then what it does.
fn chip((key, action): (&str, &str)) -> String {
    format!("{{white-bg}}{{black-fg}} {key} {{/black-fg}}{{/white-bg}} {action}")
}

/// The help popup: every key and what it does.
fn render_help(screen: &mut Screen, theme: &Theme, cols: u16, rows: u16) {
    let lines: Vec<String> = help::LINES
        .iter()
        .map(|(keys, text)| {
            format!(
                "{{bold}}{keys:<width$}{{/bold}}{text}",
                width = help::KEY_WIDTH
            )
        })
        .collect();
    render_text_popup(screen, theme, help::area(cols, rows), " Help ", &lines);
}

/// The About popup: what the running vtop2 is.
fn render_about(screen: &mut Screen, theme: &Theme, cols: u16, rows: u16) {
    render_text_popup(
        screen,
        theme,
        about::area(cols, rows),
        " About ",
        &about::lines(),
    );
}

/// A popup of text lines over a Close button, on top of everything, in the
/// Process List's colours.
fn render_text_popup(
    screen: &mut Screen,
    theme: &Theme,
    (left, top, width, height): (i32, i32, i32, i32),
    label: &str,
    lines: &[String],
) {
    let popup = Element {
        left,
        top,
        width,
        height,
        style: Attr::fg(theme.table),
        border: Some(Attr::fg(theme.table_border)),
        ..Element::default()
    };
    popup.render(screen);
    for (row, line) in lines.iter().enumerate() {
        let y = top + 1 + row as i32;
        if y >= top + height - 1 {
            break;
        }
        Element {
            left: left + 2,
            top: y,
            width: width - 4,
            height: 1,
            style: Attr::fg(theme.table),
            content: line.clone(),
            ..Element::default()
        }
        .render(screen);
    }
    let close = chip(help::CLOSE);
    let close_width = (help::CLOSE.0.chars().count() + help::CLOSE.1.chars().count() + 3) as i32;
    if height >= 5 {
        Element {
            left: left + (width - close_width) / 2,
            top: top + height - 2,
            width: close_width,
            height: 1,
            style: Attr::fg(theme.table),
            content: close,
            ..Element::default()
        }
        .render(screen);
    }
    popup.label(label).render(screen);
}

/// The Theme Picker, on top of everything, in the theme it previews: the
/// Process List's border and item colours.
fn render_picker(screen: &mut Screen, theme: &Theme, view: PickerView, cols: u16, rows: u16) {
    let (left, top, width, height) = picker::area(cols, rows);
    let popup = Element {
        left,
        top,
        width,
        height,
        style: Attr::fg(theme.table),
        border: Some(Attr::fg(theme.table_border)),
        ..Element::default()
    };
    popup.render(screen);
    // The rows scrolling and clicks use, so a clipped list leaves the blank
    // line above the buttons empty.
    let visible = picker::visible_rows(cols, rows).max(0) as usize;
    let names = themes::names();
    let shown = names.iter().enumerate().skip(view.scroll).take(visible);
    for (row, (index, name)) in shown.enumerate() {
        let (fg, bg) = if index == view.selected {
            (theme.selected_fg, theme.selected_bg)
        } else {
            (theme.item_fg, theme.item_bg)
        };
        Element {
            left: left + 1,
            top: top + 1 + row as i32,
            width: width - 2,
            height: 1,
            style: Attr {
                bold: false,
                fg,
                bg,
            },
            content: format!(" {name}"),
            ..Element::default()
        }
        .render(screen);
    }
    if let Some((y, apply, cancel)) = picker::buttons(cols, rows) {
        for (button, span) in [(picker::APPLY, apply), (picker::CANCEL, cancel)] {
            Element {
                left: span.start,
                top: y,
                width: span.end - span.start,
                height: 1,
                style: Attr::fg(theme.table),
                content: chip(button),
                ..Element::default()
            }
            .render(screen);
        }
    }
    popup.label(" Theme ").render(screen);
}

/// The chart box content vtop built: braille rows, with the current value
/// spliced into the first row in white.
fn chart_content(history: &History, zoom: ZoomLevel, width: usize, height: usize) -> String {
    let Some(frame) = chart::render(history, zoom, width, height) else {
        return String::new();
    };
    let mut content = String::new();
    for (i, row) in frame.rows.iter().enumerate() {
        content.push_str(row);
        if i == 0 {
            content.push_str(&format!("{{white-fg}}{}{{/white-fg}}", frame.percent));
        }
        content.push('\n');
    }
    content
}

/// JavaScript's `x.toFixed(digits)` for non-negative `x`.
///
/// Both languages round the exact binary value; they differ only on an exact
/// tie, which happens when `x · 2^(digits+1)` is an odd integer. JavaScript
/// rounds those up and Rust rounds them to even: `(0.125).toFixed(2)` is
/// "0.13", while `format!("{:.2}", 0.125)` gives "0.12".
pub fn to_fixed(x: f64, digits: u32) -> String {
    let doubled = x * f64::from(2u32.pow(digits + 1));
    let is_tie = doubled.fract() == 0.0 && doubled.rem_euclid(2.0) == 1.0;
    if !is_tie {
        return format!("{x:.*}", digits as usize);
    }
    let scale = 10u64.pow(digits);
    let n = (x * scale as f64).ceil() as u64;
    if digits == 0 {
        n.to_string()
    } else {
        format!(
            "{}.{:0width$}",
            n / scale,
            n % scale,
            width = digits as usize
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_fixed_matches_javascript() {
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(1.005, 2), "1.00"); // 1.005 is really 1.00499…
        assert_eq!(to_fixed(0.5, 2), "0.50");
        assert_eq!(to_fixed(12.25, 1), "12.3");
        assert_eq!(to_fixed(2.0, 2), "2.00");
    }

    #[test]
    fn layout_floors_percentages() {
        let layout = Layout::new(81, 25);
        assert_eq!(layout.graph_height, 12);
        assert_eq!(layout.memory_width, 40);
        assert_eq!(layout.process_width, 41);
        assert_eq!(layout.bottom_height, 10);
    }
}

//! Themes: the twelve colour schemes ported from vtop, embedded in the binary.
//!
//! The JSON files in `themes/` are vtop's, unchanged (credited in NOTICE).
//! A colour a theme leaves out means the terminal default, as in blessed.

use ratatui::style::Color;
use serde::Deserialize;

use crate::colour::{TermColour, convert};

pub const DEFAULT_THEME: &str = "parallax";

/// Every bundled theme, sorted by name, as vtop listed them.
const THEMES: [(&str, &str); 12] = [
    ("acid", include_str!("../themes/acid.json")),
    ("becca", include_str!("../themes/becca.json")),
    ("brew", include_str!("../themes/brew.json")),
    ("certs", include_str!("../themes/certs.json")),
    ("dark", include_str!("../themes/dark.json")),
    ("gooey", include_str!("../themes/gooey.json")),
    ("gruvbox", include_str!("../themes/gruvbox.json")),
    ("monokai", include_str!("../themes/monokai.json")),
    ("nord", include_str!("../themes/nord.json")),
    ("parallax", include_str!("../themes/parallax.json")),
    ("seti", include_str!("../themes/seti.json")),
    ("wizard", include_str!("../themes/wizard.json")),
];

/// The names `--theme` accepts.
#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    THEMES.iter().map(|(name, _)| *name)
}

/// A theme with every colour resolved for the terminal.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// The Header's "vtop2" text.
    pub title: Color,
    /// Braille dots in the CPU Chart and Memory Chart.
    pub chart: Color,
    pub chart_border: Color,
    /// The Process List's bold column header row.
    pub table: Color,
    pub table_border: Color,
    pub selected_fg: Color,
    pub selected_bg: Color,
    pub item_fg: Color,
    pub item_bg: Color,
    pub footer: Color,
}

#[derive(Debug, PartialEq, Eq)]
pub struct UnknownTheme(pub String);

impl std::fmt::Display for UnknownTheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // vtop's wording.
        write!(f, "The theme '{}' does not exist.", self.0)
    }
}

impl std::error::Error for UnknownTheme {}

impl Theme {
    pub fn by_name(name: &str) -> Result<Theme, UnknownTheme> {
        let (_, json) = THEMES
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| UnknownTheme(name.to_owned()))?;
        let file: ThemeFile = serde_json::from_str(json).expect("bundled themes are valid JSON");
        Ok(file.resolve())
    }
}

/// The JSON schema of a vtop theme.
#[derive(Debug, Deserialize)]
struct ThemeFile {
    title: Fg,
    chart: Panel,
    table: Table,
    footer: Fg,
}

#[derive(Debug, Default, Deserialize)]
struct Fg {
    fg: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct FgBg {
    fg: Option<String>,
    bg: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Panel {
    fg: Option<String>,
    #[serde(default)]
    border: Fg,
}

#[derive(Debug, Deserialize)]
struct Table {
    fg: Option<String>,
    #[serde(default)]
    items: Items,
    #[serde(default)]
    border: Fg,
}

#[derive(Debug, Default, Deserialize)]
struct Items {
    #[serde(default)]
    selected: FgBg,
    #[serde(default)]
    item: FgBg,
}

impl ThemeFile {
    fn resolve(&self) -> Theme {
        let c = |colour: &Option<String>| {
            colour
                .as_deref()
                .map_or(TermColour::Default, convert)
                .to_ratatui()
        };
        Theme {
            title: c(&self.title.fg),
            chart: c(&self.chart.fg),
            chart_border: c(&self.chart.border.fg),
            table: c(&self.table.fg),
            table_border: c(&self.table.border.fg),
            selected_fg: c(&self.table.items.selected.fg),
            selected_bg: c(&self.table.items.selected.bg),
            item_fg: c(&self.table.items.item.fg),
            item_bg: c(&self.table.items.item.bg),
            footer: c(&self.footer.fg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_theme_loads() {
        for name in names() {
            Theme::by_name(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        assert_eq!(names().count(), 12);
    }

    #[test]
    fn names_are_sorted_and_match_the_files() {
        let names: Vec<_> = names().collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);

        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/themes");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| {
                e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .trim_end_matches(".json")
                    .to_owned()
            })
            .collect();
        files.sort_unstable();
        assert_eq!(names, files);
    }

    #[test]
    fn unknown_theme_uses_vtops_message() {
        let err = Theme::by_name("nope").unwrap_err();
        assert_eq!(err.to_string(), "The theme 'nope' does not exist.");
    }

    #[test]
    fn parallax_resolves_like_blessed() {
        let theme = Theme::by_name(DEFAULT_THEME).unwrap();
        assert_eq!(theme.title, Color::Indexed(135)); // #a537fd
        assert_eq!(theme.chart_border, Color::Indexed(43)); // #00ebbe
        assert_eq!(theme.table, Color::Reset); // "fg"
        assert_eq!(theme.selected_bg, Color::Indexed(135));
        assert_eq!(theme.selected_fg, Color::Reset);
        assert_eq!(theme.item_bg, Color::Reset); // not set
    }

    #[test]
    fn named_colours_use_basic_sgr() {
        let wizard = Theme::by_name("wizard").unwrap();
        assert_eq!(wizard.chart_border, Color::Gray); // "white" is index 7
        assert_eq!(wizard.item_bg, Color::Black); // #000000 is index 0
    }
}

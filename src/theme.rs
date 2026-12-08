//! Themes: the twelve colour schemes ported from vtop, embedded in the binary.
//!
//! The JSON files in `themes/` are vtop's (credited in NOTICE), except that
//! seti and certs draw their borders in grey instead of black.
//! A colour a theme leaves out means the terminal default, as in blessed.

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

/// The names `--theme` accepts, in the Theme Picker's order.
pub fn names() -> [&'static str; 12] {
    THEMES.map(|(name, _)| name)
}

/// A theme with every colour resolved the way blessed resolved it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// The Header's "vtop2" text.
    pub title: TermColour,
    /// Braille dots in the CPU Chart and Memory Chart.
    pub chart: TermColour,
    pub chart_border: TermColour,
    /// The Process List's bold column header row.
    pub table: TermColour,
    pub table_border: TermColour,
    pub selected_fg: TermColour,
    pub selected_bg: TermColour,
    pub item_fg: TermColour,
    pub item_bg: TermColour,
    pub footer: TermColour,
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
        let c = |colour: &Option<String>| colour.as_deref().map_or(TermColour::Default, convert);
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
        assert_eq!(names().len(), 12);
    }

    #[test]
    fn names_are_sorted_and_match_the_files() {
        let names: Vec<_> = names().to_vec();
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
        assert_eq!(theme.title, TermColour::Indexed(135)); // #a537fd
        assert_eq!(theme.chart_border, TermColour::Indexed(43)); // #00ebbe
        assert_eq!(theme.table, TermColour::Default); // "fg"
        assert_eq!(theme.selected_bg, TermColour::Indexed(135));
        assert_eq!(theme.selected_fg, TermColour::Default);
        assert_eq!(theme.item_bg, TermColour::Default); // not set
    }

    #[test]
    fn named_colours_resolve_to_basic_indices() {
        let wizard = Theme::by_name("wizard").unwrap();
        assert_eq!(wizard.chart_border, TermColour::Indexed(7)); // "white"
        assert_eq!(wizard.item_bg, TermColour::Indexed(0)); // #000000
    }
}

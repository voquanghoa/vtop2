//! The Theme Picker: a popup listing the bundled themes. Moving through it
//! previews each theme on the whole screen; Enter keeps the theme, Esc goes
//! back to the one in use before. Not in vtop: one of vtop2's improvements.

use crate::input::ListCommand;
use crate::list::ListState;
use crate::theme;

/// Popup width, borders included.
pub const WIDTH: i32 = 32;

/// Rows below the list: a blank line and the buttons.
const FOOTER_ROWS: i32 = 2;

/// The buttons, in the Footer's style: a key chip, then what it does.
pub const APPLY: (&str, &str) = ("Enter", "Apply");
pub const CANCEL: (&str, &str) = ("Esc", "Cancel");
/// Spaces between the two buttons.
const BUTTON_GAP: i32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePicker {
    list: ListState,
    /// The theme in use when the picker opened, restored by Esc.
    original: usize,
}

impl ThemePicker {
    /// Opens with the theme in use selected.
    pub fn open(current: usize, visible: i64) -> Self {
        let mut list = ListState::default();
        list.set_items(theme::names().len(), None, visible);
        list.select(current as i64, visible);
        Self {
            list,
            original: current,
        }
    }

    pub fn apply(&mut self, command: ListCommand, visible: i64) {
        self.list.apply(command, visible);
    }

    /// Keeps the selected theme in view after a resize.
    pub fn resize(&mut self, visible: i64) {
        self.list.resize(visible);
    }

    /// The theme being previewed.
    pub fn selected(&self) -> usize {
        self.list.selected()
    }

    /// The first visible theme.
    pub fn scroll(&self) -> usize {
        self.list.base()
    }

    pub fn original(&self) -> usize {
        self.original
    }
}

/// Where the popup sits: centred, as tall as the themes allow, borders
/// included. Returns (left, top, width, height).
pub fn area(cols: u16, rows: u16) -> (i32, i32, i32, i32) {
    let (cols, rows) = (i32::from(cols), i32::from(rows));
    let height = (theme::names().len() as i32 + 2 + FOOTER_ROWS)
        .min(rows - 2)
        .max(3 + FOOTER_ROWS);
    let width = WIDTH.min(cols).max(3);
    (
        ((cols - width) / 2).max(0),
        ((rows - height) / 2).max(0),
        width,
        height,
    )
}

/// Themes visible at once inside the popup.
pub fn visible_rows(cols: u16, rows: u16) -> i64 {
    i64::from(area(cols, rows).3 - 2 - FOOTER_ROWS)
}

/// A button's on-screen width: ` key ` then ` label`.
fn button_width((key, label): (&str, &str)) -> i32 {
    (key.len() + label.len() + 3) as i32
}

/// The buttons' row and column spans: (y, apply x range, cancel x range).
/// `None` when the popup is too narrow to show them.
pub fn buttons(cols: u16, rows: u16) -> Option<(i32, std::ops::Range<i32>, std::ops::Range<i32>)> {
    let (left, top, width, height) = area(cols, rows);
    let total = button_width(APPLY) + BUTTON_GAP + button_width(CANCEL);
    let inner = width - 2;
    if inner < total {
        return None;
    }
    let start = left + 1 + (inner - total) / 2;
    let apply = start..start + button_width(APPLY);
    let cancel_start = apply.end + BUTTON_GAP;
    let cancel = cancel_start..cancel_start + button_width(CANCEL);
    Some((top + height - 2, apply, cancel))
}

/// What a click at (x, y) means to the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// A theme row: the index among the visible rows.
    Row(i64),
    Apply,
    Cancel,
    None,
}

pub fn click(cols: u16, rows: u16, x: i32, y: i32) -> Click {
    let (left, top, width, _) = area(cols, rows);
    if let Some((row, apply, cancel)) = buttons(cols, rows)
        && y == row
    {
        if apply.contains(&x) {
            return Click::Apply;
        }
        if cancel.contains(&x) {
            return Click::Cancel;
        }
    }
    let list_top = top + 1;
    let inside_x = x > left && x < left + width - 1;
    let row = i64::from(y - list_top);
    if inside_x && row >= 0 && row < visible_rows(cols, rows) {
        Click::Row(row)
    } else {
        Click::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_on_the_current_theme_and_scrolls_to_it() {
        let picker = ThemePicker::open(11, 5);
        assert_eq!(
            (picker.selected(), picker.scroll(), picker.original()),
            (11, 7, 11)
        );
    }

    #[test]
    fn popup_is_centred_and_shrinks_with_the_terminal() {
        assert_eq!(area(80, 24), (24, 1, 32, 22));
        assert_eq!(visible_rows(80, 24), 18);
        assert_eq!(area(80, 10), (24, 1, 32, 8));
        assert_eq!(visible_rows(80, 10), 4);
        assert_eq!(area(10, 3), (0, 0, 10, 5));
    }

    #[test]
    fn buttons_are_centred_on_the_second_last_row() {
        // Inner width 30, buttons 13 + 3 + 12 = 28 wide.
        assert_eq!(buttons(80, 24), Some((21, 26..39, 42..54)));
        assert_eq!(buttons(20, 24), None);
    }

    #[test]
    fn clicks_hit_rows_and_buttons() {
        assert_eq!(click(80, 24, 30, 2), Click::Row(0));
        assert_eq!(click(80, 24, 30, 19), Click::Row(17));
        assert_eq!(click(80, 24, 30, 20), Click::None); // the blank line
        assert_eq!(click(80, 24, 26, 21), Click::Apply);
        assert_eq!(click(80, 24, 53, 21), Click::Cancel);
        assert_eq!(click(80, 24, 40, 21), Click::None); // between the buttons
        assert_eq!(click(80, 24, 24, 2), Click::None); // the border
    }
}

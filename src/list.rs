//! Process List selection and scrolling: a port of blessed 0.1.81's `List`
//! (`select`, `move`, `setItems`) and `ScrollableBox` (`scroll`, `scrollTo`).
//!
//! Scrolling follows blessed exactly. On every refresh vtop called
//! `setItems`, which first selects row 0 and then the previous row again, so
//! the view snaps until the selected row is the last visible one. vtop users
//! saw this, so vtop2 keeps it. The port is checked against blessed itself
//! (tools/reference/list.js).

use crate::input::ListCommand;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListState {
    selected: i64,
    /// First visible row (blessed's `childBase`).
    base: i64,
    /// Selected row's offset inside the view (blessed's `childOffset`).
    offset: i64,
    initialized: bool,
    len: i64,
}

impl ListState {
    pub fn selected(&self) -> usize {
        self.selected as usize
    }

    /// The first visible row.
    pub fn base(&self) -> usize {
        self.base as usize
    }

    /// blessed's `select`: clamps `index` to the items and scrolls it into view.
    pub fn select(&mut self, index: i64, visible: i64) {
        if self.len == 0 {
            self.selected = 0;
            self.scroll_to(0, visible);
            return;
        }
        let index = index.clamp(0, self.len - 1);
        if self.selected == index && self.initialized {
            return;
        }
        self.initialized = true;
        self.selected = index;
        self.scroll_to(self.selected, visible);
    }

    /// blessed's `move` (and `up` / `down`, which move by -1 / +1).
    pub fn move_by(&mut self, offset: i64, visible: i64) {
        self.select(self.selected + offset, visible);
    }

    /// One of the list's key or mouse bindings, as blessed implemented it.
    pub fn apply(&mut self, command: ListCommand, visible: i64) {
        let shown = visible.min(self.len);
        match command {
            ListCommand::Move(by) => self.move_by(by, visible),
            ListCommand::Select(row) => self.select(row, visible),
            ListCommand::First => self.select(0, visible),
            ListCommand::Last => self.select(self.len - 1, visible),
            // `-(h / 2) | 0` truncates toward zero in JavaScript.
            ListCommand::HalfPageUp => self.move_by(-(visible / 2), visible),
            ListCommand::HalfPageDown => self.move_by(visible / 2, visible),
            ListCommand::PageUp => self.move_by(-visible, visible),
            ListCommand::PageDown => self.move_by(visible, visible),
            ListCommand::ViewTop => self.move_by(self.base - self.selected, visible),
            ListCommand::ViewMiddle => self.move_by(self.base + shown / 2 - self.selected, visible),
            // blessed used `down(n)`, and `down(0)` moves by one.
            ListCommand::ViewBottom => {
                let by = self.base + shown - self.selected;
                self.move_by(if by == 0 { 1 } else { by }, visible);
            }
        }
    }

    /// blessed's `setItems`, as vtop's draw called it with fresh rows. `keep`
    /// is where the previously selected row is in the new rows, if it is
    /// still there. blessed compared row text; vtop2 compares the Process
    /// Group (docs/adr/0005-selection-follows-process-group.md).
    pub fn set_items(&mut self, len: usize, keep: Option<usize>, visible: i64) {
        let original = self.len;
        let selected = self.selected;
        self.select(0, visible);
        self.len = len as i64;
        match keep {
            Some(index) => self.select(index as i64, visible),
            None if self.len == original => self.select(selected, visible),
            None => self.select(selected.min(self.len - 1), visible),
        }
    }

    /// The list's `resize` handler: keeps the selected row in view.
    pub fn resize(&mut self, visible: i64) {
        if visible > self.selected {
            self.base = 0;
            self.offset = self.selected;
        } else {
            self.base = self.selected - visible + 1;
            self.offset = visible - 1;
        }
    }

    /// blessed's `scrollTo`.
    fn scroll_to(&mut self, row: i64, visible: i64) {
        self.scroll(0, visible);
        self.scroll(row - (self.base + self.offset), visible);
    }

    /// blessed's `ScrollableBox.scroll`.
    fn scroll(&mut self, by: i64, visible: i64) {
        let previous_base = self.base;
        self.offset += by;
        if self.offset > visible - 1 {
            let d = self.offset - (visible - 1);
            self.offset -= d;
            self.base += d;
        } else if self.offset < 0 {
            let d = self.offset;
            self.offset -= d;
            self.base += d;
        }
        self.base = self.base.max(0);
        if self.base == previous_base {
            return;
        }
        // The list's own content is empty: one line.
        let max = (1 - visible).max(0);
        let emax = (self.len - visible).max(0);
        self.base = self.base.min(emax.max(max)).max(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_is_clamped_and_scrolled_into_view() {
        let mut list = ListState::default();
        list.set_items(20, None, 5);
        list.select(12, 5);
        assert_eq!((list.selected(), list.base()), (12, 8));
        list.move_by(100, 5);
        assert_eq!((list.selected(), list.base()), (19, 15));
        list.move_by(-1, 5);
        assert_eq!((list.selected(), list.base()), (18, 15));
    }

    #[test]
    fn view_relative_commands() {
        let mut list = ListState::default();
        list.set_items(20, None, 5);
        list.select(12, 5); // view shows rows 8..=12
        list.apply(ListCommand::ViewTop, 5);
        assert_eq!(list.selected(), 8);
        list.apply(ListCommand::ViewMiddle, 5);
        assert_eq!(list.selected(), 10);
        list.apply(ListCommand::ViewBottom, 5);
        assert_eq!(list.selected(), 13); // blessed's "one too far"
        list.apply(ListCommand::HalfPageUp, 5);
        assert_eq!(list.selected(), 11);
        list.apply(ListCommand::Last, 5);
        assert_eq!(list.selected(), 19);
        list.apply(ListCommand::First, 5);
        assert_eq!((list.selected(), list.base()), (0, 0));
    }

    #[test]
    fn refresh_snaps_the_selected_row_to_the_bottom() {
        let mut list = ListState::default();
        list.set_items(20, None, 5);
        list.select(12, 5);
        list.move_by(-3, 5); // row 9 now shown near the top of the view
        assert_eq!((list.selected(), list.base()), (9, 8));
        list.set_items(20, None, 5);
        assert_eq!((list.selected(), list.base()), (9, 5));
    }
}

/// Compares against blessed's own List, generated by `tools/reference/list.js`
/// into `tests/fixtures/list.json`.
#[cfg(test)]
mod reference_tests {
    use super::*;
    use serde_json::Value;

    const FIXTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/list.json"
    ));

    #[test]
    fn matches_blessed_list() {
        let sequences: Vec<Value> = serde_json::from_str(FIXTURES).unwrap();
        assert!(!sequences.is_empty());
        for (n, sequence) in sequences.iter().enumerate() {
            let visible = sequence["height"].as_i64().unwrap();
            let mut list = ListState::default();
            for (step, op) in sequence["ops"].as_array().unwrap().iter().enumerate() {
                let int = |key: &str| op[key].as_i64().unwrap();
                match op["op"].as_str().unwrap() {
                    "up" => list.move_by(-1, visible),
                    "down" => list.move_by(1, visible),
                    "move" => list.move_by(int("by"), visible),
                    "select" => list.select(int("index"), visible),
                    "setItems" => {
                        let keep = usize::try_from(int("keep")).ok();
                        list.set_items(int("count") as usize, keep, visible);
                    }
                    other => panic!("unknown op {other}"),
                }
                assert_eq!(
                    (list.selected() as i64, list.base() as i64),
                    (int("selected"), int("base")),
                    "sequence {n} step {step}: {op}"
                );
            }
        }
    }
}

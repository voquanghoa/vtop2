//! Keyboard and mouse handling: what each key and click asks for.
//!
//! vtop2's own key map (docs/adr/0009-own-key-bindings.md): arrows and
//! paging keys move, punctuation and `⌫` act, and letters and digits find a
//! process by its first character. These are the Process List's keys; the
//! Dashboard sends a key here only when the Process List is the Focused
//! Panel, or when the key works in every Panel
//! (docs/adr/0013-keys-act-on-the-focused-panel.md).

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::sensors::SortOrder;
use crate::ui::Direction;

/// What a key or mouse event asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    /// The first `⌫` of `⌫⌫`: keep the selection on its Process Group, so
    /// the second `⌫` kills the group that was selected.
    HoldSelection,
    /// Kill Group: terminate every process in the selected Process Group.
    KillGroup,
    Sort(SortOrder),
    /// A click on the Process List's header row, this many characters from
    /// the left of the table.
    HeaderClick(i32),
    List(ListCommand),
    /// Select the next Process Group whose name starts with this character.
    Find(char),
    /// Freeze or resume the Process List.
    TogglePause,
    OpenThemePicker,
    OpenHelp,
    /// `.` or `F1`: the About popup.
    OpenAbout,
    /// `!`: run the Update the Notice offers.
    Update,
    /// Enter: Process Details for the selected Process Group.
    OpenDetails,
    /// Tab / Shift+Tab: focus the next / previous Panel.
    FocusNext,
    FocusPrevious,
    /// An arrow the Focused Panel does not use: focus the Panel beside it.
    MoveFocus(Direction),
    /// Space: Full Screen for the Focused Panel, or back.
    ToggleFullScreen,
}

/// Process List movements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCommand {
    /// Move the selection by this many rows.
    Move(i64),
    /// Select this row (clamped).
    Select(i64),
    First,
    Last,
    HalfPageUp,
    HalfPageDown,
    PageUp,
    PageDown,
}

/// Keyboard state: the previous key, for `⌫⌫`.
#[derive(Debug, Default)]
pub struct Input {
    last_was_delete: bool,
}

impl Input {
    /// Forgets the previous key, so the next `⌫` starts a new `⌫⌫`.
    pub fn reset(&mut self) {
        self.last_was_delete = false;
    }

    /// The actions for one key press.
    pub fn key(&mut self, event: KeyEvent) -> Vec<Action> {
        let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
        let delete = matches!(event.code, KeyCode::Backspace | KeyCode::Delete) && !ctrl;
        let kill = self.last_was_delete && delete;
        self.last_was_delete = delete && !kill;
        if delete {
            return vec![if kill {
                Action::KillGroup
            } else {
                Action::HoldSelection
            }];
        }

        let action = match event.code {
            KeyCode::Char('c') if ctrl => Action::Quit,
            KeyCode::Char('u') if ctrl => Action::List(ListCommand::HalfPageUp),
            KeyCode::Char('d') if ctrl => Action::List(ListCommand::HalfPageDown),
            KeyCode::Char('b') if ctrl => Action::List(ListCommand::PageUp),
            KeyCode::Char('f') if ctrl => Action::List(ListCommand::PageDown),
            _ if ctrl => return Vec::new(),
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => Action::Quit,
            KeyCode::Up => Action::List(ListCommand::Move(-1)),
            KeyCode::Down => Action::List(ListCommand::Move(1)),
            KeyCode::Home => Action::List(ListCommand::First),
            KeyCode::End => Action::List(ListCommand::Last),
            KeyCode::Left => Action::MoveFocus(Direction::Left),
            KeyCode::Right => Action::MoveFocus(Direction::Right),
            KeyCode::PageUp => Action::List(ListCommand::PageUp),
            KeyCode::PageDown => Action::List(ListCommand::PageDown),
            KeyCode::Char('[') => Action::Sort(SortOrder::CPU),
            KeyCode::Char(']') => Action::Sort(SortOrder::MEMORY),
            KeyCode::Char('\\') => Action::OpenThemePicker,
            KeyCode::Char('|') => Action::TogglePause,
            KeyCode::Char('?') => Action::OpenHelp,
            KeyCode::Char('.') | KeyCode::F(1) => Action::OpenAbout,
            KeyCode::Char('!') => Action::Update,
            KeyCode::Enter => Action::OpenDetails,
            KeyCode::Tab => Action::FocusNext,
            KeyCode::BackTab => Action::FocusPrevious,
            KeyCode::Char(' ') => Action::ToggleFullScreen,
            KeyCode::Char(c) if c.is_alphanumeric() => Action::Find(c),
            _ => return Vec::new(),
        };
        vec![action]
    }

    /// The actions for a mouse event. `list` is the list's area (left, top,
    /// width, height), with the header row just above it, and `base` its
    /// first visible row.
    pub fn mouse(
        &mut self,
        event: MouseEvent,
        list: (i32, i32, i32, i32),
        base: usize,
    ) -> Vec<Action> {
        let (left, top, width, height) = list;
        let (x, y) = (i32::from(event.column), i32::from(event.row));
        if x < left || x >= left + width || y < top - 1 || y >= top + height {
            return Vec::new();
        }
        let click = event.kind == MouseEventKind::Up(MouseButton::Left);
        if y == top - 1 {
            return if click {
                vec![Action::HeaderClick(x - left)]
            } else {
                Vec::new()
            };
        }
        match event.kind {
            // blessed's list: the wheel moves the selection by two rows.
            MouseEventKind::ScrollDown => vec![Action::List(ListCommand::Move(2))],
            MouseEventKind::ScrollUp => vec![Action::List(ListCommand::Move(-2))],
            // A click selects the row under the pointer.
            _ if click => vec![Action::List(ListCommand::Select(
                base as i64 + i64::from(y - top),
            ))],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(input: &mut Input, code: KeyCode, modifiers: KeyModifiers) -> Vec<Action> {
        input.key(KeyEvent::new(code, modifiers))
    }

    fn key(input: &mut Input, code: KeyCode) -> Vec<Action> {
        press(input, code, KeyModifiers::NONE)
    }

    fn ch(input: &mut Input, c: char) -> Vec<Action> {
        key(input, KeyCode::Char(c))
    }

    #[test]
    fn quit_keys() {
        let mut input = Input::default();
        assert_eq!(ch(&mut input, 'q'), vec![Action::Quit]);
        assert_eq!(ch(&mut input, 'Q'), vec![Action::Quit]);
        assert_eq!(key(&mut input, KeyCode::Esc), vec![Action::Quit]);
        assert_eq!(
            press(&mut input, KeyCode::Char('c'), KeyModifiers::CONTROL),
            vec![Action::Quit]
        );
    }

    #[test]
    fn two_deletes_in_a_row_kill() {
        let mut input = Input::default();
        assert_eq!(
            key(&mut input, KeyCode::Backspace),
            vec![Action::HoldSelection]
        );
        assert_eq!(key(&mut input, KeyCode::Backspace), vec![Action::KillGroup]);
        // A third press starts over, so ⌫⌫⌫ kills once.
        assert_eq!(
            key(&mut input, KeyCode::Backspace),
            vec![Action::HoldSelection]
        );
        assert_eq!(key(&mut input, KeyCode::Delete), vec![Action::KillGroup]);
        key(&mut input, KeyCode::Delete);
        key(&mut input, KeyCode::Down);
        assert_eq!(
            key(&mut input, KeyCode::Delete),
            vec![Action::HoldSelection]
        );
        // Letters no longer arm anything: d d is a find.
        assert_eq!(ch(&mut input, 'd'), vec![Action::Find('d')]);
        assert_eq!(ch(&mut input, 'd'), vec![Action::Find('d')]);
    }

    #[test]
    fn arrows_and_paging_keys_move() {
        let mut input = Input::default();
        let list = |c| vec![Action::List(c)];
        assert_eq!(key(&mut input, KeyCode::Up), list(ListCommand::Move(-1)));
        assert_eq!(key(&mut input, KeyCode::Down), list(ListCommand::Move(1)));
        assert_eq!(key(&mut input, KeyCode::Home), list(ListCommand::First));
        assert_eq!(key(&mut input, KeyCode::End), list(ListCommand::Last));
        assert_eq!(key(&mut input, KeyCode::PageUp), list(ListCommand::PageUp));
        assert_eq!(
            key(&mut input, KeyCode::PageDown),
            list(ListCommand::PageDown)
        );
        let ctrl = |input: &mut Input, c| press(input, KeyCode::Char(c), KeyModifiers::CONTROL);
        assert_eq!(ctrl(&mut input, 'u'), list(ListCommand::HalfPageUp));
        assert_eq!(ctrl(&mut input, 'd'), list(ListCommand::HalfPageDown));
        assert_eq!(ctrl(&mut input, 'b'), list(ListCommand::PageUp));
        assert_eq!(ctrl(&mut input, 'f'), list(ListCommand::PageDown));
    }

    #[test]
    fn punctuation_keys() {
        let mut input = Input::default();
        assert_eq!(ch(&mut input, '['), vec![Action::Sort(SortOrder::CPU)]);
        assert_eq!(ch(&mut input, ']'), vec![Action::Sort(SortOrder::MEMORY)]);
        assert_eq!(ch(&mut input, '\\'), vec![Action::OpenThemePicker]);
        assert_eq!(ch(&mut input, '|'), vec![Action::TogglePause]);
        assert_eq!(ch(&mut input, '?'), vec![Action::OpenHelp]);
        assert_eq!(ch(&mut input, '.'), vec![Action::OpenAbout]);
        assert_eq!(key(&mut input, KeyCode::F(1)), vec![Action::OpenAbout]);
        assert_eq!(key(&mut input, KeyCode::Enter), vec![Action::OpenDetails]);
        // Zooming belongs to a focused chart: the Dashboard handles it.
        assert_eq!(ch(&mut input, '+'), vec![]);
    }

    #[test]
    fn panel_keys() {
        let mut input = Input::default();
        assert_eq!(key(&mut input, KeyCode::Tab), vec![Action::FocusNext]);
        assert_eq!(
            key(&mut input, KeyCode::BackTab),
            vec![Action::FocusPrevious]
        );
        assert_eq!(
            key(&mut input, KeyCode::Left),
            vec![Action::MoveFocus(Direction::Left)]
        );
        assert_eq!(
            key(&mut input, KeyCode::Right),
            vec![Action::MoveFocus(Direction::Right)]
        );
        assert_eq!(ch(&mut input, ' '), vec![Action::ToggleFullScreen]);
    }

    #[test]
    fn letters_and_digits_find_except_q() {
        let mut input = Input::default();
        assert_eq!(ch(&mut input, 'c'), vec![Action::Find('c')]);
        assert_eq!(ch(&mut input, 'G'), vec![Action::Find('G')]);
        assert_eq!(ch(&mut input, '7'), vec![Action::Find('7')]);
        assert_eq!(ch(&mut input, 't'), vec![Action::Find('t')]);
        assert_eq!(ch(&mut input, 'q'), vec![Action::Quit]);
    }

    #[test]
    fn mouse_inside_the_list_and_on_its_header() {
        let mut input = Input::default();
        let list = (41, 15, 38, 7);
        let at = |kind, column, row| MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
        let click = MouseEventKind::Up(MouseButton::Left);
        assert_eq!(
            input.mouse(at(MouseEventKind::ScrollDown, 50, 16), list, 0),
            vec![Action::List(ListCommand::Move(2))]
        );
        assert_eq!(
            input.mouse(at(MouseEventKind::ScrollUp, 50, 16), list, 0),
            vec![Action::List(ListCommand::Move(-2))]
        );
        assert_eq!(
            input.mouse(at(MouseEventKind::ScrollDown, 10, 16), list, 0),
            vec![]
        );
        assert_eq!(
            input.mouse(at(click, 50, 18), list, 4),
            vec![Action::List(ListCommand::Select(7))]
        );
        // The header row sits just above the list.
        assert_eq!(
            input.mouse(at(click, 60, 14), list, 0),
            vec![Action::HeaderClick(19)]
        );
        assert_eq!(
            input.mouse(at(MouseEventKind::ScrollDown, 60, 14), list, 0),
            vec![]
        );
        assert_eq!(input.mouse(at(click, 60, 13), list, 0), vec![]);
    }
}

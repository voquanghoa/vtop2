//! Keyboard and mouse handling, in vtop's order: first vtop's own keypress
//! handler (quit, `dd`, sort, zoom), then the Process List's blessed key
//! bindings (`keys: true, vi: true`).

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::sensors::SortOrder;

/// What a key or mouse event asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    /// The first `d` of `dd`: keep the selection on its Process Group, so the
    /// second `d` kills the group that was selected.
    HoldSelection,
    /// Kill Group: terminate every process in the selected Process Group.
    KillGroup,
    Sort(SortOrder),
    ZoomIn,
    ZoomOut,
    List(ListCommand),
    /// `t`: open the Theme Picker (not in vtop).
    OpenThemePicker,
}

/// Process List movements, as blessed's list bindings define them.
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
    /// `H`: the first visible row.
    ViewTop,
    /// `M`: the middle of the view.
    ViewMiddle,
    /// `L`: the last visible row.
    ViewBottom,
}

/// A key as blessed named it: lower-case name plus modifiers.
struct Key {
    name: String,
    shift: bool,
    ctrl: bool,
}

impl Key {
    fn from_event(event: KeyEvent) -> Option<Key> {
        let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
        let mut shift = event.modifiers.contains(KeyModifiers::SHIFT);
        let name = match event.code {
            KeyCode::Char(c) => {
                shift |= c.is_ascii_uppercase();
                c.to_ascii_lowercase().to_string()
            }
            KeyCode::Up => "up".into(),
            KeyCode::Down => "down".into(),
            KeyCode::Left => "left".into(),
            KeyCode::Right => "right".into(),
            KeyCode::Esc => "escape".into(),
            KeyCode::Enter => "enter".into(),
            _ => return None,
        };
        Some(Key { name, shift, ctrl })
    }

    fn is(&self, name: &str) -> bool {
        self.name == name
    }
}

/// Keyboard state: vtop remembered the previous key for `dd`.
#[derive(Debug, Default)]
pub struct Input {
    last_was_d: bool,
}

impl Input {
    /// The actions for one key press, in the order vtop performed them.
    pub fn key(&mut self, event: KeyEvent) -> Vec<Action> {
        let Some(key) = Key::from_event(event) else {
            self.last_was_d = false;
            return Vec::new();
        };
        let mut actions = Vec::new();

        // vtop's handler.
        if key.is("q") || key.is("escape") || (key.is("c") && key.ctrl) {
            return vec![Action::Quit];
        }
        // vtop2's own key, unused by vtop and by blessed's list.
        if key.is("t") && !key.ctrl {
            self.last_was_d = false;
            return vec![Action::OpenThemePicker];
        }
        // vtop matched on the key name alone, so Ctrl+D (half a page down)
        // could also arm or fire `dd`. vtop2 only counts plain `d` presses.
        let plain_d = key.is("d") && !key.ctrl;
        if self.last_was_d && plain_d {
            actions.push(Action::KillGroup);
        } else if plain_d {
            actions.push(Action::HoldSelection);
        }
        if key.is("c") {
            actions.push(Action::Sort(SortOrder::Cpu));
        }
        if key.is("m") {
            actions.push(Action::Sort(SortOrder::Memory));
        }
        self.last_was_d = plain_d;
        if key.is("left") || key.is("h") {
            actions.push(Action::ZoomIn);
        } else if key.is("right") || key.is("l") {
            actions.push(Action::ZoomOut);
        }

        // The Process List's bindings (the first match wins).
        let list = if key.is("up") || key.is("k") {
            Some(ListCommand::Move(-1))
        } else if key.is("down") || key.is("j") {
            Some(ListCommand::Move(1))
        } else if key.is("u") && key.ctrl {
            Some(ListCommand::HalfPageUp)
        } else if key.is("d") && key.ctrl {
            Some(ListCommand::HalfPageDown)
        } else if key.is("b") && key.ctrl {
            Some(ListCommand::PageUp)
        } else if key.is("f") && key.ctrl {
            Some(ListCommand::PageDown)
        } else if key.is("h") && key.shift {
            Some(ListCommand::ViewTop)
        } else if key.is("m") && key.shift {
            Some(ListCommand::ViewMiddle)
        } else if key.is("l") && key.shift {
            Some(ListCommand::ViewBottom)
        } else if key.is("g") && !key.shift {
            Some(ListCommand::First)
        } else if key.is("g") && key.shift {
            Some(ListCommand::Last)
        } else {
            None
        };
        actions.extend(list.map(Action::List));
        actions
    }

    /// The actions for a mouse event. `list` is the list's area (left, top,
    /// width, height) and `base` its first visible row.
    pub fn mouse(
        &mut self,
        event: MouseEvent,
        list: (i32, i32, i32, i32),
        base: usize,
    ) -> Vec<Action> {
        let (left, top, width, height) = list;
        let (x, y) = (i32::from(event.column), i32::from(event.row));
        let inside = x >= left && x < left + width && y >= top && y < top + height;
        if !inside {
            return Vec::new();
        }
        match event.kind {
            // blessed's list: the wheel moves the selection by two rows.
            MouseEventKind::ScrollDown => vec![Action::List(ListCommand::Move(2))],
            MouseEventKind::ScrollUp => vec![Action::List(ListCommand::Move(-2))],
            // A click selects the row under the pointer.
            MouseEventKind::Up(MouseButton::Left) => {
                vec![Action::List(ListCommand::Select(
                    base as i64 + i64::from(y - top),
                ))]
            }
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

    fn ch(input: &mut Input, c: char) -> Vec<Action> {
        press(input, KeyCode::Char(c), KeyModifiers::NONE)
    }

    #[test]
    fn quit_keys() {
        let mut input = Input::default();
        assert_eq!(ch(&mut input, 'q'), vec![Action::Quit]);
        assert_eq!(
            press(&mut input, KeyCode::Esc, KeyModifiers::NONE),
            vec![Action::Quit]
        );
        assert_eq!(
            press(&mut input, KeyCode::Char('c'), KeyModifiers::CONTROL),
            vec![Action::Quit]
        );
    }

    #[test]
    fn dd_kills_only_after_two_plain_ds_in_a_row() {
        let mut input = Input::default();
        assert_eq!(ch(&mut input, 'd'), vec![Action::HoldSelection]);
        assert_eq!(ch(&mut input, 'd'), vec![Action::KillGroup]);
        assert_eq!(ch(&mut input, 'd'), vec![Action::KillGroup]); // like vtop: ddd kills twice
        ch(&mut input, 'j');
        assert_eq!(ch(&mut input, 'd'), vec![Action::HoldSelection]);
        let ctrl_d = press(&mut input, KeyCode::Char('d'), KeyModifiers::CONTROL);
        assert_eq!(ctrl_d, vec![Action::List(ListCommand::HalfPageDown)]);
        let ctrl_d = press(&mut input, KeyCode::Char('d'), KeyModifiers::CONTROL);
        assert_eq!(ctrl_d, vec![Action::List(ListCommand::HalfPageDown)]);
    }

    #[test]
    fn vtop_and_list_bindings_both_apply() {
        let mut input = Input::default();
        assert_eq!(
            ch(&mut input, 'j'),
            vec![Action::List(ListCommand::Move(1))]
        );
        assert_eq!(
            press(&mut input, KeyCode::Up, KeyModifiers::NONE),
            vec![Action::List(ListCommand::Move(-1))]
        );
        assert_eq!(ch(&mut input, 'h'), vec![Action::ZoomIn]);
        assert_eq!(ch(&mut input, 'l'), vec![Action::ZoomOut]);
        assert_eq!(
            press(&mut input, KeyCode::Left, KeyModifiers::NONE),
            vec![Action::ZoomIn]
        );
        // Shift+H / Shift+L: vtop zoomed (it matched the name) and the list moved.
        assert_eq!(
            ch(&mut input, 'H'),
            vec![Action::ZoomIn, Action::List(ListCommand::ViewTop)]
        );
        assert_eq!(
            ch(&mut input, 'L'),
            vec![Action::ZoomOut, Action::List(ListCommand::ViewBottom)]
        );
        // Shift+M sorted by memory and moved to the middle of the view.
        assert_eq!(
            ch(&mut input, 'M'),
            vec![
                Action::Sort(SortOrder::Memory),
                Action::List(ListCommand::ViewMiddle)
            ]
        );
        assert_eq!(ch(&mut input, 'c'), vec![Action::Sort(SortOrder::Cpu)]);
        assert_eq!(ch(&mut input, 'g'), vec![Action::List(ListCommand::First)]);
        assert_eq!(ch(&mut input, 'G'), vec![Action::List(ListCommand::Last)]);
    }

    #[test]
    fn t_opens_the_theme_picker() {
        let mut input = Input::default();
        assert_eq!(ch(&mut input, 't'), vec![Action::OpenThemePicker]);
        assert_eq!(ch(&mut input, 'T'), vec![Action::OpenThemePicker]);
        ch(&mut input, 'd');
        ch(&mut input, 't');
        assert_eq!(ch(&mut input, 'd'), vec![Action::HoldSelection]); // t broke the dd
    }

    #[test]
    fn mouse_wheel_and_click_inside_the_list_only() {
        let mut input = Input::default();
        let list = (41, 15, 38, 7);
        let at = |kind, column, row| MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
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
        let click = at(MouseEventKind::Up(MouseButton::Left), 50, 18);
        assert_eq!(
            input.mouse(click, list, 4),
            vec![Action::List(ListCommand::Select(7))]
        );
    }
}

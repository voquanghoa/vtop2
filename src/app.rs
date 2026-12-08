//! Application state and the main event loop.

use std::io;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Alignment;
use ratatui::style::Style;
use ratatui::widgets::Paragraph;

use crate::cli::Cli;
use crate::theme::Theme;

pub struct App {
    theme: Theme,
    update_interval: Duration,
    quit_at: Option<Instant>,
    should_quit: bool,
}

impl App {
    pub fn new(cli: &Cli, theme: Theme) -> Self {
        let quit_at =
            (cli.quit_after > 0).then(|| Instant::now() + Duration::from_secs(cli.quit_after));
        Self {
            theme,
            update_interval: Duration::from_millis(cli.update_interval),
            quit_at,
            should_quit: false,
        }
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let mut next_draw = Instant::now();
        while !self.should_quit {
            let now = Instant::now();
            if self.quit_at.is_some_and(|t| now >= t) {
                break;
            }
            if now >= next_draw {
                terminal.draw(|frame| self.draw(frame))?;
                next_draw = now + self.update_interval;
            }
            let timeout = next_draw.saturating_duration_since(Instant::now());
            if event::poll(timeout)? {
                self.handle_event(event::read()?);
            }
        }
        Ok(())
    }

    fn handle_event(&mut self, event: Event) {
        if let Event::Key(key) = event
            && key.kind == KeyEventKind::Press
            && is_quit_key(key)
        {
            self.should_quit = true;
        }
    }

    fn draw(&self, frame: &mut Frame) {
        let placeholder = Paragraph::new("vtop2 - work in progress (press q to quit)")
            .alignment(Alignment::Center)
            .style(Style::default().fg(self.theme.title));
        frame.render_widget(placeholder, frame.area());
    }
}

/// `q`, `Esc` and `Ctrl+C` quit, as in vtop.
fn is_quit_key(key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => true,
        KeyCode::Char('c') => key.modifiers.contains(KeyModifiers::CONTROL),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_keys() {
        assert!(is_quit_key(KeyEvent::new(
            KeyCode::Char('q'),
            KeyModifiers::NONE
        )));
        assert!(is_quit_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
        assert!(is_quit_key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL
        )));
        assert!(!is_quit_key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::NONE
        )));
        assert!(!is_quit_key(KeyEvent::new(
            KeyCode::Char('j'),
            KeyModifiers::NONE
        )));
    }
}

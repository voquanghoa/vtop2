mod app;
// Not drawn on screen until the layout lands (PLAN.md phase 5).
#[allow(dead_code)]
mod braille;
#[allow(dead_code)]
mod chart;
mod cli;
mod colour;
#[allow(dead_code, unused_imports)]
mod sensors;
mod theme;

use std::io;

use clap::Parser;
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;

use crate::app::App;
use crate::cli::Cli;
use crate::theme::Theme;

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    let theme = match Theme::by_name(&cli.theme) {
        Ok(theme) => theme,
        Err(err) => {
            // vtop printed this to stdout and exited with status 1.
            println!("{err}");
            std::process::exit(1);
        }
    };

    // ratatui::init enters the alternate screen and raw mode, and installs a
    // panic hook that restores the terminal before the panic message prints.
    let mut terminal = ratatui::init();
    if cli.mouse {
        execute!(io::stdout(), EnableMouseCapture)?;
    }

    let result = App::new(&cli, theme).run(&mut terminal);

    if cli.mouse {
        let _ = execute!(io::stdout(), DisableMouseCapture);
    }
    ratatui::restore();
    result
}

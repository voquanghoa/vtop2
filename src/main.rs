mod app;
mod blessed;
mod braille;
mod chart;
mod cli;
mod colour;
mod dashboard;
mod input;
mod list;
mod sensors;
mod table;
mod theme;
mod ui;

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

    let result = match App::new(&cli, theme) {
        Ok(app) => app.run(&mut terminal),
        Err(err) => Err(io::Error::other(err.to_string())),
    };

    if cli.mouse {
        let _ = execute!(io::stdout(), DisableMouseCapture);
    }
    ratatui::restore();
    result
}

mod app;
mod blessed;
mod braille;
mod chart;
mod cli;
mod colour;
mod config;
mod dashboard;
mod details;
mod fuzzy;
mod help;
mod input;
mod list;
mod picker;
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

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    // --theme, else the theme saved by the Theme Picker, else parallax.
    let config = config::path();
    let saved = config.as_deref().and_then(config::saved_theme);
    let theme = match config::startup_theme(cli.theme.as_deref(), saved) {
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

    let result = match App::new(&cli, theme, config) {
        Ok(app) => app.run(&mut terminal),
        Err(err) => Err(io::Error::other(err.to_string())),
    };

    if cli.mouse {
        let _ = execute!(io::stdout(), DisableMouseCapture);
    }
    ratatui::restore();
    result
}

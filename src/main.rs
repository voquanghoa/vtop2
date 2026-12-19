mod about;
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
mod notice;
mod overview;
mod picker;
mod sensors;
mod table;
mod theme;
mod ui;
mod update;

use std::io;
use std::path::Path;

use clap::Parser;
use ratatui::crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;

use crate::app::{App, Exit, Updates};
use crate::cli::Cli;
use crate::notice::Notice;
use crate::update::{Answer, InstallMethod, State};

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

    // The Update Check runs on its own thread; the screen does not wait.
    let checks = cli.update_check && config.as_deref().is_none_or(config::check_updates);
    let state_path = update::state_path().filter(|_| checks);
    let method = InstallMethod::current();
    let updates = state_path.as_deref().map(|path| {
        let state = State::load(path);
        Updates {
            method: method.clone(),
            check: state
                .check_due(update::now())
                .then(|| update::check_in_background(path.to_owned())),
            state,
        }
    });

    // ratatui::init enters the alternate screen and raw mode, and installs a
    // panic hook that restores the terminal before the panic message prints.
    let mut terminal = ratatui::init();
    if cli.mouse {
        execute!(io::stdout(), EnableMouseCapture)?;
    }

    let overview = cli.overview && config.as_deref().is_none_or(config::show_overview);
    let result = match App::new(&cli, theme, config.clone(), updates, overview) {
        Ok(app) => app.run(&mut terminal),
        Err(err) => Err(io::Error::other(err.to_string())),
    };

    if cli.mouse {
        let _ = execute!(io::stdout(), DisableMouseCapture);
    }
    ratatui::restore();
    let (exit, notice) = result?;
    if let (Some(notice), Some(path)) = (notice, state_path) {
        after_the_screen(&cli, exit, &notice, &method, &path, config.as_deref())?;
    }
    Ok(())
}

/// Once the screen is gone: run the Update asked for with `!`, or after `q`
/// or Esc offer it.
fn after_the_screen(
    cli: &Cli,
    exit: Exit,
    notice: &Notice,
    method: &InstallMethod,
    state_path: &Path,
    config: Option<&Path>,
) -> io::Result<()> {
    let version = &notice.version;
    match exit {
        Exit::Silent => {}
        Exit::Update => {
            if !update::run(method, version) {
                // Leave the error on screen until it has been read.
                println!("\nPress Enter to go back to vtop2.");
                io::stdin().read_line(&mut String::new())?;
            }
            return Err(update::restart(method));
        }
        Exit::Quit if cli.quit_after > 0 || !update::interactive() => {}
        Exit::Quit if !method.can_update() => {
            println!("{}", update::manual_message(method, version))
        }
        Exit::Quit => {
            let mut state = State::load(state_path);
            if state.should_ask(version, update::now()) {
                let answer = update::prompt(version, config)?;
                if answer == Answer::Yes {
                    update::run(method, version);
                } else {
                    state.answer(answer, version, update::now());
                    // If it cannot be saved, the next quit just asks again.
                    let _ = state.save(state_path);
                }
            }
        }
    }
    Ok(())
}

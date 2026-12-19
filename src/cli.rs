//! Command-line options, mirroring vtop's flags.

use clap::Parser;

/// `--theme` help, listing the bundled themes as vtop did.
const THEME_HELP: &str = "Colour theme, overriding the one saved with `\\` (default: parallax) \
     [acid|amber|becca|blueprint|brew|candy|certs|champagne|citrus|dark|deep-sea|emerald|gooey|gruvbox|matrix|mono|monokai|nord|parallax|prism|rose-gold|sage|sandstone|seti|slate|synthwave|tropical|velvet|wizard]";

/// Graphical activity monitor for the terminal, inspired by vtop.
#[derive(Debug, Parser)]
#[command(name = "vtop2", version, about)]
pub struct Cli {
    /// `None` when not given: then the saved theme, or the default, is used.
    #[arg(short = 't', long, value_name = "name", help = THEME_HELP)]
    pub theme: Option<String>,

    /// Disable mouse interactivity
    #[arg(long = "no-mouse", action = clap::ArgAction::SetFalse)]
    pub mouse: bool,

    /// Quit after the given number of seconds (0 = never)
    #[arg(long, value_name = "seconds", default_value_t = 0)]
    pub quit_after: u64,

    /// Milliseconds between screen updates
    #[arg(long, value_name = "milliseconds", default_value_t = 300,
          value_parser = clap::value_parser!(u64).range(1..))]
    pub update_interval: u64,

    /// Do not check for a new version (to turn it off for good, put
    /// `check_updates = false` in the config file)
    #[arg(long = "no-update-check", action = clap::ArgAction::SetFalse)]
    pub update_check: bool,

    /// Hide the Overview and show vtop's layout (to hide it for good, put
    /// `overview = false` in the config file)
    #[arg(long = "no-overview", action = clap::ArgAction::SetFalse)]
    pub overview: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("vtop2").chain(args.iter().copied())).unwrap()
    }

    #[test]
    fn defaults_match_vtop() {
        let cli = parse(&[]);
        assert_eq!(cli.theme, None);
        assert!(cli.mouse);
        assert_eq!(cli.quit_after, 0);
        assert_eq!(cli.update_interval, 300);
        assert!(cli.update_check);
        assert!(cli.overview);
    }

    #[test]
    fn flags_are_parsed() {
        let cli = parse(&[
            "-t",
            "nord",
            "--no-mouse",
            "--quit-after",
            "5",
            "--update-interval",
            "100",
            "--no-update-check",
            "--no-overview",
        ]);
        assert_eq!(cli.theme.as_deref(), Some("nord"));
        assert!(!cli.mouse);
        assert_eq!(cli.quit_after, 5);
        assert_eq!(cli.update_interval, 100);
        assert!(!cli.update_check);
        assert!(!cli.overview);
    }

    #[test]
    fn theme_help_lists_every_bundled_theme() {
        let names: Vec<_> = crate::theme::names().to_vec();
        assert!(THEME_HELP.ends_with(&format!("[{}]", names.join("|"))));
    }

    #[test]
    fn zero_update_interval_is_rejected() {
        assert!(Cli::try_parse_from(["vtop2", "--update-interval", "0"]).is_err());
    }
}

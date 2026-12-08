//! Command-line options, mirroring vtop's flags.

use clap::Parser;

/// A graphical activity monitor for the command line, inspired by vtop.
#[derive(Debug, Parser)]
#[command(name = "vtop2", version, about)]
pub struct Cli {
    /// Colour theme
    #[arg(short = 't', long, value_name = "name", default_value = "parallax")]
    pub theme: String,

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
        assert_eq!(cli.theme, "parallax");
        assert!(cli.mouse);
        assert_eq!(cli.quit_after, 0);
        assert_eq!(cli.update_interval, 300);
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
        ]);
        assert_eq!(cli.theme, "nord");
        assert!(!cli.mouse);
        assert_eq!(cli.quit_after, 5);
        assert_eq!(cli.update_interval, 100);
    }

    #[test]
    fn zero_update_interval_is_rejected() {
        assert!(Cli::try_parse_from(["vtop2", "--update-interval", "0"]).is_err());
    }
}

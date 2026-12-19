//! The config file: where the Theme Picker saves the theme it applied.
//!
//! `$XDG_CONFIG_HOME/vtop2/config.toml`, or `~/.config/vtop2/config.toml`
//! (on macOS too, like most command-line tools):
//!
//! ```toml
//! theme = "nord"
//! check_updates = false  # never check for a new version
//! overview = false       # vtop's layout, without the Overview
//! ```
//!
//! The theme in use at startup is `--theme` if given, else the saved theme,
//! else parallax (docs/adr/0008-config-file.md).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::theme::{DEFAULT_THEME, Theme, UnknownTheme};

/// Where the config file lives, from `$XDG_CONFIG_HOME` and `$HOME`. `None`
/// when neither is set to an absolute path.
pub fn path_from(xdg_config_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let absolute = |v: OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    let base = xdg_config_home
        .and_then(absolute)
        .or_else(|| home.and_then(absolute).map(|home| home.join(".config")))?;
    Some(base.join("vtop2").join("config.toml"))
}

/// The config file for this user.
pub fn path() -> Option<PathBuf> {
    path_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// The saved theme, if the file exists, parses and names a theme.
pub fn saved_theme(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let table: toml::Table = text.parse().ok()?;
    let name = table.get("theme")?.as_str()?;
    Theme::by_name(name).is_ok().then(|| name.to_owned())
}

/// `false` only if the file says `check_updates = false`.
pub fn check_updates(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| table.get("check_updates")?.as_bool())
        .unwrap_or(true)
}

/// `false` only if the file says `overview = false`.
pub fn show_overview(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| table.get("overview")?.as_bool())
        .unwrap_or(true)
}

/// Saves `theme`, keeping any other settings already in the file.
pub fn save_theme(path: &Path, theme: &str) -> std::io::Result<()> {
    let mut table: toml::Table = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or_default();
    table.insert("theme".into(), toml::Value::String(theme.into()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = toml::to_string(&table).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

/// The theme to start with: `--theme` wins, then the saved theme, then the
/// default. An unknown `--theme` is an error, as in vtop; a saved theme that
/// is no longer valid is ignored.
pub fn startup_theme(cli: Option<&str>, saved: Option<String>) -> Result<String, UnknownTheme> {
    match cli {
        Some(name) => Theme::by_name(name).map(|_| name.to_owned()),
        None => Ok(saved.unwrap_or_else(|| DEFAULT_THEME.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_checks_are_on_unless_the_file_says_false() {
        let dir = std::env::temp_dir().join(format!("vtop2-checks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        assert!(check_updates(&path), "no file");
        std::fs::write(&path, "theme = \"nord\"\n").unwrap();
        assert!(check_updates(&path));
        std::fs::write(&path, "check_updates = false\n").unwrap();
        assert!(!check_updates(&path));
        // Saving a theme keeps the setting.
        save_theme(&path, "acid").unwrap();
        assert!(!check_updates(&path));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_overview_is_on_unless_the_file_says_false() {
        let dir = std::env::temp_dir().join(format!("vtop2-overview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        assert!(show_overview(&path), "no file");
        std::fs::write(&path, "overview = true\n").unwrap();
        assert!(show_overview(&path));
        std::fs::write(&path, "overview = false\n").unwrap();
        assert!(!show_overview(&path));
        save_theme(&path, "acid").unwrap();
        assert!(!show_overview(&path));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vtop2-config-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("vtop2").join("config.toml")
    }

    #[test]
    fn path_prefers_xdg_config_home_then_home() {
        assert_eq!(
            path_from(Some("/xdg".into()), Some("/home/me".into())),
            Some(PathBuf::from("/xdg/vtop2/config.toml"))
        );
        assert_eq!(
            path_from(None, Some("/home/me".into())),
            Some(PathBuf::from("/home/me/.config/vtop2/config.toml"))
        );
        // Relative values are ignored, as the XDG spec says.
        assert_eq!(
            path_from(Some("rel".into()), Some("/home/me".into())),
            Some(PathBuf::from("/home/me/.config/vtop2/config.toml"))
        );
        assert_eq!(path_from(None, None), None);
    }

    #[test]
    fn cli_wins_then_saved_then_default() {
        assert_eq!(
            startup_theme(Some("nord"), Some("seti".into())),
            Ok("nord".into())
        );
        assert_eq!(startup_theme(None, Some("seti".into())), Ok("seti".into()));
        assert_eq!(startup_theme(None, None), Ok("parallax".into()));
        assert_eq!(
            startup_theme(Some("nope"), Some("seti".into())),
            Err(UnknownTheme("nope".into()))
        );
    }

    #[test]
    fn save_creates_the_file_and_load_reads_it_back() {
        let path = scratch("roundtrip");
        assert_eq!(saved_theme(&path), None);
        save_theme(&path, "gruvbox").unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "theme = \"gruvbox\"\n"
        );
        assert_eq!(saved_theme(&path), Some("gruvbox".into()));
        save_theme(&path, "nord").unwrap();
        assert_eq!(saved_theme(&path), Some("nord".into()));
    }

    #[test]
    fn save_keeps_other_settings_and_bad_files_are_ignored() {
        let path = scratch("other");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "future = 1\ntheme = \"acid\"\n").unwrap();
        save_theme(&path, "dark").unwrap();
        let table: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(table["future"].as_integer(), Some(1));
        assert_eq!(table["theme"].as_str(), Some("dark"));

        std::fs::write(&path, "theme = \"no-such-theme\"\n").unwrap();
        assert_eq!(saved_theme(&path), None);
        std::fs::write(&path, "not toml at all [").unwrap();
        assert_eq!(saved_theme(&path), None);
        // A broken file is replaced on the next save.
        save_theme(&path, "brew").unwrap();
        assert_eq!(saved_theme(&path), Some("brew".into()));
    }
}

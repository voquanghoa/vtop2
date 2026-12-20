//! The config file: where the Theme Picker saves the theme it applied, and
//! each chart its Zoom Level.
//!
//! `$XDG_CONFIG_HOME/vtop2/config.toml`, or `~/.config/vtop2/config.toml`
//! (on macOS too, like most command-line tools):
//!
//! ```toml
//! theme = "nord"
//! check_updates = false  # never check for a new version
//! overview = false       # vtop's layout, without the Overview
//! cpu_zoom = 2           # columns per Sample: 0.125, 0.25 … 4 or 8
//! memory_zoom = 0.25
//! ```
//!
//! The theme in use at startup is `--theme` if given, else the saved theme,
//! else parallax (docs/adr/0008-config-file.md).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::chart::ZoomLevel;
use crate::theme::{DEFAULT_THEME, Theme, UnknownTheme};

/// The config keys of the CPU Chart's and the Memory Chart's Zoom Levels.
pub const CPU_ZOOM: &str = "cpu_zoom";
pub const MEMORY_ZOOM: &str = "memory_zoom";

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

/// A chart's saved Zoom Level, or the default if the file has none or an
/// invalid one.
pub fn zoom(path: &Path, key: &str) -> ZoomLevel {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| match table.get(key)? {
            toml::Value::Float(f) => Some(*f),
            toml::Value::Integer(i) => Some(*i as f64),
            _ => None,
        })
        .and_then(ZoomLevel::from_scale)
        .unwrap_or_default()
}

/// Saves `theme`, keeping any other settings already in the file.
pub fn save_theme(path: &Path, theme: &str) -> std::io::Result<()> {
    save(path, "theme", Some(toml::Value::String(theme.into())))
}

/// Saves a chart's Zoom Level. The default one is removed from the file, so
/// the file only holds what differs from the defaults.
pub fn save_zoom(path: &Path, key: &str, zoom: ZoomLevel) -> std::io::Result<()> {
    let scale = zoom.scale();
    let value = if zoom == ZoomLevel::default() {
        None
    } else if scale >= 1.0 {
        Some(toml::Value::Integer(scale as i64))
    } else {
        Some(toml::Value::Float(scale))
    };
    save(path, key, value)
}

/// Sets `key` to `value`, or removes it, keeping the other settings.
fn save(path: &Path, key: &str, value: Option<toml::Value>) -> std::io::Result<()> {
    let mut table: toml::Table = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or_default();
    match value {
        Some(value) => table.insert(key.into(), value),
        None => table.remove(key),
    };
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

    #[test]
    fn zoom_levels_are_saved_per_chart_and_the_default_is_removed() {
        let path = scratch("zoom");
        assert_eq!(zoom(&path, CPU_ZOOM), ZoomLevel::default());
        let mut two = ZoomLevel::default();
        two.zoom_in();
        let mut quarter = ZoomLevel::default();
        quarter.zoom_out();
        quarter.zoom_out();
        save_theme(&path, "nord").unwrap();
        save_zoom(&path, CPU_ZOOM, two).unwrap();
        save_zoom(&path, MEMORY_ZOOM, quarter).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("cpu_zoom = 2\n"), "{text}");
        assert!(text.contains("memory_zoom = 0.25\n"), "{text}");
        assert_eq!(zoom(&path, CPU_ZOOM), two);
        assert_eq!(zoom(&path, MEMORY_ZOOM), quarter);
        save_zoom(&path, CPU_ZOOM, ZoomLevel::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("cpu_zoom"), "{text}");
        assert_eq!(saved_theme(&path), Some("nord".into()));
        // Only the seven Zoom Levels are read; anything else is the default.
        for bad in ["3", "16", "0.3", "\"2\"", "-1"] {
            std::fs::write(&path, format!("memory_zoom = {bad}\n")).unwrap();
            assert_eq!(zoom(&path, MEMORY_ZOOM), ZoomLevel::default(), "{bad}");
        }
        std::fs::write(&path, "memory_zoom = 0.125\ncpu_zoom = 8.0\n").unwrap();
        assert_eq!(zoom(&path, MEMORY_ZOOM).scale(), 0.125);
        assert_eq!(zoom(&path, CPU_ZOOM).scale(), 8.0);
    }
}

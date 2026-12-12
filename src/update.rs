//! The Update Check, the Update Notice's state and the Update itself.
//!
//! vtop2 never replaces its own binary: an Update runs the tool that
//! installed it (docs/adr/0011-update-through-the-installer.md).

use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use serde::{Deserialize, Serialize};

/// The version that is running.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Redirects to the newest Release's page, whose URL ends in its tag. Unlike
/// GitHub's API it has no rate limit.
pub const LATEST_URL: &str = "https://github.com/voquanghoa/vtop2/releases/latest";

const INSTALL_SCRIPT: &str = "https://raw.githubusercontent.com/voquanghoa/vtop2/main/install.sh";

/// How long between Update Checks, and how long "No" silences the Prompt.
const DAY: u64 = 24 * 60 * 60;

/// How this copy of vtop2 was installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallMethod {
    /// Under Homebrew's `Cellar`; `prefix` is the directory holding it.
    Homebrew { prefix: PathBuf },
    /// By install.sh, into its default directory on Linux.
    Script { dir: PathBuf },
    /// In the Nix store. Nix updates it, but vtop2 cannot tell which Nix
    /// command (`nix run`, `nix profile`) the user used, so it only says
    /// what to run.
    Nix,
    /// Built from source or copied by hand: vtop2 cannot update it.
    Manual,
}

impl InstallMethod {
    /// `exe` is the running binary with symlinks resolved.
    pub fn detect(exe: &Path, home: Option<&Path>, linux: bool) -> Self {
        let text = exe.to_string_lossy();
        if let Some((prefix, _)) = text.split_once("/Cellar/vtop2/") {
            return InstallMethod::Homebrew {
                prefix: PathBuf::from(prefix),
            };
        }
        if exe.starts_with("/nix/store") {
            return InstallMethod::Nix;
        }
        match (exe.parent(), home) {
            (Some(dir), Some(home)) if linux && dir == home.join(".local/bin") => {
                InstallMethod::Script {
                    dir: dir.to_owned(),
                }
            }
            _ => InstallMethod::Manual,
        }
    }

    pub fn current() -> Self {
        let Ok(exe) = std::env::current_exe().and_then(|exe| exe.canonicalize()) else {
            return InstallMethod::Manual;
        };
        let home = std::env::var_os("HOME").map(PathBuf::from);
        Self::detect(&exe, home.as_deref(), cfg!(target_os = "linux"))
    }

    pub fn can_update(&self) -> bool {
        matches!(
            self,
            InstallMethod::Homebrew { .. } | InstallMethod::Script { .. }
        )
    }

    /// The shell command that updates this copy, as shown to the user.
    pub fn command(&self) -> Option<String> {
        match self {
            // `;`, not `&&`: `brew update` fails when any tap is broken,
            // even one that has nothing to do with vtop2.
            InstallMethod::Homebrew { .. } => {
                Some("brew update; brew upgrade voquanghoa/tap/vtop2".to_owned())
            }
            InstallMethod::Script { .. } => Some(format!("curl -LsSf {INSTALL_SCRIPT} | sh")),
            InstallMethod::Nix | InstallMethod::Manual => None,
        }
    }

    /// Where the binary is after an Update. Homebrew's versioned directory
    /// changes, so this is its stable link.
    fn installed_binary(&self) -> Option<PathBuf> {
        match self {
            InstallMethod::Homebrew { prefix } => Some(prefix.join("bin/vtop2")),
            InstallMethod::Script { dir } => Some(dir.join("vtop2")),
            InstallMethod::Nix | InstallMethod::Manual => None,
        }
    }
}

/// `x.y.z`, with or without a leading `v`. Anything else, such as a
/// pre-release, is not offered.
fn version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// Whether `latest` is a newer version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((version(latest), version(current)), (Some(l), Some(c)) if l > c)
}

/// What is remembered between runs. It is not a setting, so it lives apart
/// from the config file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// When the last successful Update Check ran, in Unix seconds.
    pub checked_at: u64,
    /// The newest version it found, without the `v`.
    pub latest: Option<String>,
    /// A version the user chose to skip.
    pub skipped: Option<String>,
    /// No Update Prompt before this time.
    pub ask_after: u64,
}

impl State {
    /// A missing or broken file is an empty state.
    pub fn load(path: &Path) -> State {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string(self).map_err(io::Error::other)?;
        std::fs::write(path, text)
    }

    pub fn check_due(&self, now: u64) -> bool {
        // A time in the future (the clock moved back) is due too.
        now < self.checked_at || now - self.checked_at >= DAY
    }

    /// The version to offer, if the newest one known is newer than `current`.
    pub fn available(&self, current: &str) -> Option<&str> {
        self.latest.as_deref().filter(|l| is_newer(l, current))
    }

    pub fn is_skipped(&self, version: &str) -> bool {
        self.skipped.as_deref() == Some(version)
    }

    /// Whether quitting should ask about `version`.
    pub fn should_ask(&self, version: &str, now: u64) -> bool {
        !self.is_skipped(version) && now >= self.ask_after
    }

    pub fn answer(&mut self, answer: Answer, version: &str, now: u64) {
        match answer {
            Answer::Yes => {}
            Answer::Later => self.ask_after = now + DAY,
            Answer::Skip => self.skipped = Some(version.to_owned()),
        }
    }
}

/// `$XDG_STATE_HOME/vtop2/update.toml`, or `~/.local/state/vtop2/update.toml`.
pub fn state_path_from(
    xdg_state_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    let absolute = |v: OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    let base = xdg_state_home
        .and_then(absolute)
        .or_else(|| home.and_then(absolute).map(|h| h.join(".local/state")))?;
    Some(base.join("vtop2").join("update.toml"))
}

pub fn state_path() -> Option<PathBuf> {
    state_path_from(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The version in a Release page's URL (`…/releases/tag/v0.2.0`).
fn version_in_url(url: &str) -> Option<String> {
    let (_, tag) = url.trim().rsplit_once("/releases/tag/")?;
    version(tag)?;
    Some(tag.strip_prefix('v').unwrap_or(tag).to_owned())
}

/// Asks GitHub for the newest version with the system's `curl`.
fn fetch_latest() -> Option<String> {
    let output = Command::new("curl")
        .args(["--proto", "=https", "-fsSIL", "--max-time", "10"])
        .args(["-o", "/dev/null", "-w", "%{url_effective}", LATEST_URL])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    version_in_url(&String::from_utf8_lossy(&output.stdout))
}

/// Runs the Update Check on its own thread, so it never delays the screen.
/// The receiver gets the newest version, if the check succeeds.
pub fn check_in_background(path: PathBuf) -> Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let Some(latest) = fetch_latest() else {
            return; // offline, or no curl: try again next start
        };
        let mut state = State::load(&path);
        state.checked_at = now();
        state.latest = Some(latest.clone());
        let _ = state.save(&path);
        let _ = sender.send(latest);
    });
    receiver
}

/// The answer to the Update Prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    Later,
    Skip,
}

/// `y`, `n` or `k`. Enter, Esc and Ctrl+C mean "not now".
fn answer_for(key: KeyEvent) -> Option<Answer> {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return (key.code == KeyCode::Char('c')).then_some(Answer::Later);
    }
    match key.code {
        KeyCode::Char('y' | 'Y') => Some(Answer::Yes),
        KeyCode::Char('n' | 'N') | KeyCode::Enter | KeyCode::Esc => Some(Answer::Later),
        KeyCode::Char('k' | 'K') => Some(Answer::Skip),
        _ => None,
    }
}

/// Whether there is a person to ask.
pub fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

/// The Update Prompt, after the screen is gone: one key press answers.
pub fn prompt(version: &str, config: Option<&Path>) -> io::Result<Answer> {
    println!("vtop2 {version} is available (you have {CURRENT}).");
    match config {
        Some(path) => println!(
            "To turn this off, add `check_updates = false` to {}, or use --no-update-check.",
            path.display()
        ),
        None => println!("To turn this off, use --no-update-check."),
    }
    print!("Update now? [y] Yes  [n] Later  [k] Skip this version: ");
    io::stdout().flush()?;
    enable_raw_mode()?;
    let answer = loop {
        match event::read() {
            Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                if let Some(answer) = answer_for(key) {
                    break Ok(answer);
                }
            }
            Ok(_) => {}
            Err(err) => break Err(err),
        }
    };
    disable_raw_mode()?;
    println!();
    answer
}

/// What quitting says to someone vtop2 cannot update.
pub fn manual_message(method: &InstallMethod, version: &str) -> String {
    match method {
        // `--refresh`: Nix remembers where a branch points for an hour.
        InstallMethod::Nix => format!(
            "vtop2 {version} is available (you have {CURRENT}). Update it with Nix:\n  \
             nix profile upgrade --refresh vtop2          (installed with nix profile)\n  \
             nix run --refresh github:voquanghoa/vtop2   (run without installing)"
        ),
        _ => format!("vtop2 {version} is available (you have {CURRENT}): {LATEST_URL}"),
    }
}

/// Runs the Update, showing the installer's own output. On failure it says
/// what to run by hand and returns `false`.
pub fn run(method: &InstallMethod, version: &str) -> bool {
    let (Some(command), Some(binary)) = (method.command(), method.installed_binary()) else {
        println!("{}", manual_message(method, version));
        return false;
    };
    println!("Updating vtop2 to {version}:\n  {command}\n");
    let mut shell = Command::new("sh");
    shell.args(["-c", &command]);
    if let InstallMethod::Script { dir } = method {
        shell.env("VTOP2_INSTALL_DIR", dir);
    }
    let ran = shell.status().is_ok_and(|status| status.success());
    // brew exits successfully when it finds nothing to upgrade, so ask the
    // binary what it is now.
    let updated = ran
        && Command::new(&binary)
            .arg("--version")
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(version));
    if updated {
        println!("\nvtop2 is now {version}.");
    } else {
        println!("\nThe update did not finish. To update by hand, run:\n  {command}");
    }
    updated
}

/// Replaces this process with the installed vtop2, with the same arguments.
/// Returns only if that fails.
pub fn restart(method: &InstallMethod) -> io::Error {
    use std::os::unix::process::CommandExt;
    let Some(binary) = method.installed_binary() else {
        return io::Error::other("there is no installed binary to restart");
    };
    Command::new(binary)
        .args(std::env::args_os().skip(1))
        .exec()
}

/// Opens the newest Release's page in the browser, if there is one.
pub fn open_release_page() {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let child = Command::new(opener)
        .arg(LATEST_URL)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = child {
        // Reap it without waiting on the browser here.
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_versions_compare_by_number() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.3", "0.1.3"));
        assert!(!is_newer("0.1.2", "0.1.3"));
        assert!(!is_newer("1.0.0-rc.1", "0.1.3"));
        assert!(!is_newer("nonsense", "0.1.3"));
    }

    #[test]
    fn the_version_comes_from_the_release_url() {
        let url = "https://github.com/voquanghoa/vtop2/releases/tag/v0.2.0\n";
        assert_eq!(version_in_url(url), Some("0.2.0".to_owned()));
        // No Release at all redirects to the list.
        assert_eq!(
            version_in_url("https://github.com/voquanghoa/vtop2/releases"),
            None
        );
    }

    #[test]
    fn the_install_method_comes_from_where_the_binary_is() {
        let home = Some(Path::new("/home/me"));
        let detect = |exe: &str, linux| InstallMethod::detect(Path::new(exe), home, linux);
        assert_eq!(
            detect("/opt/homebrew/Cellar/vtop2/0.1.3/bin/vtop2", false),
            InstallMethod::Homebrew {
                prefix: "/opt/homebrew".into()
            }
        );
        assert_eq!(
            detect("/home/me/.local/bin/vtop2", true),
            InstallMethod::Script {
                dir: "/home/me/.local/bin".into()
            }
        );
        // install.sh is for Linux only.
        assert_eq!(
            detect("/home/me/.local/bin/vtop2", false),
            InstallMethod::Manual
        );
        assert_eq!(
            detect("/home/me/code/vtop2/target/release/vtop2", true),
            InstallMethod::Manual
        );
        // Nix keeps every package in its store, on Linux and on macOS.
        for linux in [true, false] {
            assert_eq!(
                detect("/nix/store/abc123-vtop2-0.1.8/bin/vtop2", linux),
                InstallMethod::Nix
            );
        }
        // Only the store directory itself counts, not a name that begins like it.
        assert_eq!(detect("/nix/storefront/vtop2", true), InstallMethod::Manual);
    }

    #[test]
    fn a_nix_copy_is_told_the_nix_commands_not_updated() {
        assert!(!InstallMethod::Nix.can_update());
        assert_eq!(InstallMethod::Nix.command(), None);
        assert_eq!(InstallMethod::Nix.installed_binary(), None);
        let message = manual_message(&InstallMethod::Nix, "0.2.0");
        assert!(message.contains("nix profile upgrade --refresh vtop2"));
        assert!(message.contains("nix run --refresh github:voquanghoa/vtop2"));
        assert!(!message.contains(LATEST_URL));
        // Any other copy that cannot be updated gets the Release's address.
        assert!(manual_message(&InstallMethod::Manual, "0.2.0").contains(LATEST_URL));
    }

    #[test]
    fn homebrew_restarts_from_its_stable_link() {
        let brew = InstallMethod::Homebrew {
            prefix: "/opt/homebrew".into(),
        };
        assert_eq!(
            brew.installed_binary(),
            Some("/opt/homebrew/bin/vtop2".into())
        );
        assert!(brew.can_update());
        assert!(!InstallMethod::Manual.can_update());
        assert_eq!(InstallMethod::Manual.command(), None);
    }

    #[test]
    fn a_failing_brew_update_does_not_stop_the_upgrade() {
        let brew = InstallMethod::Homebrew {
            prefix: "/opt/homebrew".into(),
        };
        assert_eq!(
            brew.command().as_deref(),
            Some("brew update; brew upgrade voquanghoa/tap/vtop2")
        );
    }

    #[test]
    fn checks_run_at_most_once_a_day() {
        let state = State {
            checked_at: 1_000_000,
            ..State::default()
        };
        assert!(!state.check_due(1_000_000 + DAY - 1));
        assert!(state.check_due(1_000_000 + DAY));
        assert!(state.check_due(999_999), "the clock moved back");
        assert!(State::default().check_due(1_000_000));
    }

    #[test]
    fn later_silences_the_prompt_for_a_day() {
        let mut state = State::default();
        state.answer(Answer::Later, "0.2.0", 100);
        assert!(!state.should_ask("0.2.0", 100 + DAY - 1));
        assert!(state.should_ask("0.2.0", 100 + DAY));
    }

    #[test]
    fn skip_silences_only_that_version() {
        let mut state = State::default();
        state.answer(Answer::Skip, "0.2.0", 100);
        assert!(!state.should_ask("0.2.0", 100 + 10 * DAY));
        assert!(state.should_ask("0.3.0", 100));
    }

    #[test]
    fn state_survives_a_round_trip_and_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("vtop2-state-{}", std::process::id()));
        let path = dir.join("nested/update.toml");
        let state = State {
            checked_at: 5,
            latest: Some("0.2.0".into()),
            skipped: None,
            ask_after: 9,
        };
        state.save(&path).unwrap();
        assert_eq!(State::load(&path), state);
        assert_eq!(state.available("0.1.3"), Some("0.2.0"));
        assert_eq!(state.available("0.2.0"), None);
        std::fs::write(&path, "not toml [").unwrap();
        assert_eq!(State::load(&path), State::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn state_lives_under_xdg_state_home() {
        assert_eq!(
            state_path_from(Some("/x".into()), Some("/home/me".into())),
            Some("/x/vtop2/update.toml".into())
        );
        assert_eq!(
            state_path_from(None, Some("/home/me".into())),
            Some("/home/me/.local/state/vtop2/update.toml".into())
        );
        assert_eq!(state_path_from(None, None), None);
    }

    #[test]
    fn the_prompt_reads_y_n_and_k() {
        let key = |code| answer_for(KeyEvent::new(code, KeyModifiers::NONE));
        assert_eq!(key(KeyCode::Char('Y')), Some(Answer::Yes));
        assert_eq!(key(KeyCode::Char('n')), Some(Answer::Later));
        assert_eq!(key(KeyCode::Enter), Some(Answer::Later));
        assert_eq!(key(KeyCode::Char('k')), Some(Answer::Skip));
        assert_eq!(key(KeyCode::Char('x')), None);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(answer_for(ctrl_c), Some(Answer::Later));
    }
}

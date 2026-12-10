//! The Update Notice: its text, where it sits in the Footer, and the shimmer,
//! a soft light that sweeps across it every few seconds. Not in vtop.

use crate::colour::TermColour;

/// One shimmer: the sweep, then rest until the period ends.
const PERIOD_MS: u64 = 4000;
const SWEEP_MS: u64 = 1100;
/// Between frames while the light is moving.
const FRAME_MS: u64 = 50;
/// How many characters the light reaches on each side of its centre.
const REACH: f64 = 6.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub version: String,
    /// vtop2 can run the Update itself.
    pub can_update: bool,
    /// The user skipped this version: show it, but hold still.
    pub skipped: bool,
}

impl Notice {
    fn full_text(&self) -> String {
        if self.can_update {
            format!("⬆ {} available · press ! to update ", self.version)
        } else {
            format!("⬆ {} available ", self.version)
        }
    }

    /// The column it starts at and its text, at the right end of the Footer.
    /// It shortens to the version when the key bindings leave too little room.
    pub fn place(&self, cols: i32, keys_width: i32) -> (i32, String) {
        let full = self.full_text();
        let text = if keys_width + 1 + full.chars().count() as i32 <= cols {
            full
        } else {
            format!("⬆ {} ", self.version)
        };
        ((cols - text.chars().count() as i32).max(0), text)
    }
}

/// How lit character `index` of `len` is, `ms` after the notice appeared:
/// 0 not at all, 1 near the light, 2 at its centre.
pub fn glow(index: usize, len: usize, ms: u64) -> u8 {
    let phase = ms % PERIOD_MS;
    if phase >= SWEEP_MS {
        return 0;
    }
    let travel = len as f64 + 2.0 * REACH;
    let centre = -REACH + travel * phase as f64 / SWEEP_MS as f64;
    match (index as f64 - centre).abs() {
        d if d < REACH / 3.0 => 2,
        d if d < REACH => 1,
        _ => 0,
    }
}

/// Milliseconds until the shimmer next changes.
pub fn next_frame_in(ms: u64) -> u64 {
    let phase = ms % PERIOD_MS;
    if phase < SWEEP_MS {
        FRAME_MS
    } else {
        PERIOD_MS - phase
    }
}

/// `base` lit to `level`, within the 256-colour palette.
pub fn lit(base: TermColour, level: u8) -> TermColour {
    match (level, base) {
        (0, _) => base,
        (1, TermColour::Indexed(i @ 16..=231)) => {
            let cube = i - 16;
            let up = |channel: u8| (channel + 2).min(5);
            let (r, g, b) = (up(cube / 36), up(cube / 6 % 6), up(cube % 6));
            TermColour::Indexed(16 + 36 * r + 6 * g + b)
        }
        (1, TermColour::Indexed(i @ 0..=7)) => TermColour::Indexed(i + 8),
        _ => TermColour::Indexed(15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(can_update: bool) -> Notice {
        Notice {
            version: "0.2.0".into(),
            can_update,
            skipped: false,
        }
    }

    #[test]
    fn it_sits_at_the_right_end_of_the_footer() {
        let (x, text) = notice(true).place(120, 70);
        assert_eq!(text, "⬆ 0.2.0 available · press ! to update ");
        assert_eq!(x + text.chars().count() as i32, 120);
        assert_eq!(notice(false).place(120, 70).1, "⬆ 0.2.0 available ");
    }

    #[test]
    fn it_shortens_on_a_narrow_screen() {
        assert_eq!(notice(true).place(80, 70), (72, "⬆ 0.2.0 ".to_owned()));
        assert_eq!(notice(true).place(5, 70).0, 0);
    }

    #[test]
    fn the_light_crosses_once_and_then_rests() {
        let lit_at = |ms| (0..40).filter(|&i| glow(i, 40, ms) > 0).collect::<Vec<_>>();
        assert!(lit_at(100).iter().all(|&i| i < 10));
        assert!(lit_at(1000).iter().all(|&i| i > 30));
        assert!(lit_at(2000).is_empty());
        assert_eq!(lit_at(100), lit_at(100 + PERIOD_MS));
    }

    #[test]
    fn frames_are_only_drawn_while_the_light_moves() {
        assert_eq!(next_frame_in(0), FRAME_MS);
        assert_eq!(next_frame_in(SWEEP_MS), PERIOD_MS - SWEEP_MS);
    }

    #[test]
    fn lit_colours_are_brighter() {
        let purple = TermColour::Indexed(135);
        assert_eq!(lit(purple, 0), purple);
        assert_eq!(lit(purple, 1), TermColour::Indexed(219));
        assert_eq!(lit(purple, 2), TermColour::Indexed(15));
        assert_eq!(lit(TermColour::Indexed(1), 1), TermColour::Indexed(9));
        assert_eq!(lit(TermColour::Default, 1), TermColour::Indexed(15));
    }
}

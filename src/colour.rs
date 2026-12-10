//! Theme colours, resolved the way blessed 0.1.81 resolved them for vtop.
//!
//! vtop ran with `TERM=xterm-256color`, so blessed turned every theme colour
//! into an xterm-256 palette index: names map to the 16 basic colours, and hex
//! values snap to the nearest palette entry (docs/adr/0004-emulate-blessed-256-colour-rounding.md).
//! This module ports blessed's `colors.convert`, and it is checked against
//! fixtures from the original code (tools/reference/colour.js).

use std::sync::LazyLock;

use ratatui::style::Color;

/// A resolved colour: a palette index, or the terminal's default colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TermColour {
    /// The terminal's own foreground or background (blessed's `0x1ff`).
    #[default]
    Default,
    Indexed(u8),
}

impl TermColour {
    pub fn to_ratatui(self) -> Color {
        match self {
            TermColour::Default => Color::Reset,
            // The 16 basic colours go out as SGR 30–37 / 90–97, as blessed did.
            TermColour::Indexed(i) => match i {
                0 => Color::Black,
                1 => Color::Red,
                2 => Color::Green,
                3 => Color::Yellow,
                4 => Color::Blue,
                5 => Color::Magenta,
                6 => Color::Cyan,
                7 => Color::Gray,
                8 => Color::DarkGray,
                9 => Color::LightRed,
                10 => Color::LightGreen,
                11 => Color::LightYellow,
                12 => Color::LightBlue,
                13 => Color::LightMagenta,
                14 => Color::LightCyan,
                15 => Color::White,
                _ => Color::Indexed(i),
            },
        }
    }
}

/// blessed's `colors.convert` for a string.
///
/// `-` and spaces are removed first, then a known name is looked up
/// (case-sensitive). Anything else is treated as hex if it starts with `#`.
/// Every other string becomes the terminal default, as in blessed.
pub fn convert(colour: &str) -> TermColour {
    let colour: String = colour.chars().filter(|&c| c != '-' && c != ' ').collect();
    if let Some(named) = named(&colour) {
        return named;
    }
    if !colour.starts_with('#') {
        return TermColour::Default;
    }
    let [r, g, b] = hex_to_rgb(&colour);
    TermColour::Indexed(nearest(r, g, b))
}

fn named(name: &str) -> Option<TermColour> {
    let index = match name {
        "default" | "normal" | "bg" | "fg" => return Some(TermColour::Default),
        "black" => 0,
        "red" => 1,
        "green" => 2,
        "yellow" => 3,
        "blue" => 4,
        "magenta" => 5,
        "cyan" => 6,
        "white" | "lightgrey" | "lightgray" | "brightgrey" | "brightgray" => 7,
        "lightblack" | "brightblack" | "grey" | "gray" => 8,
        "lightred" | "brightred" => 9,
        "lightgreen" | "brightgreen" => 10,
        "lightyellow" | "brightyellow" => 11,
        "lightblue" | "brightblue" => 12,
        "lightmagenta" | "brightmagenta" => 13,
        "lightcyan" | "brightcyan" => 14,
        "lightwhite" | "brightwhite" => 15,
        _ => return None,
    };
    Some(TermColour::Indexed(index))
}

/// blessed's `hexToRGB`. A 4-character `#rgb` is expanded to `#rrggbb`. Then
/// `parseInt(…, 16)` reads the leading hex digits (no digits gives `NaN`, which
/// becomes 0), and the channels are taken from the low 24 bits.
fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let chars: Vec<char> = hex.chars().collect();
    let expanded: String = if chars.len() == 4 {
        [
            chars[0], chars[1], chars[1], chars[2], chars[2], chars[3], chars[3],
        ]
        .iter()
        .collect()
    } else {
        hex.to_owned()
    };
    // JavaScript's `>>` works on the value modulo 2^32. Wrapping arithmetic
    // gives the same low 32 bits for any number of digits a colour would have.
    let value = expanded
        .chars()
        .skip(1)
        .map_while(|c| c.to_digit(16))
        .fold(0u32, |acc, digit| acc.wrapping_mul(16).wrapping_add(digit));
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}

/// blessed's `colors.match`, including its cache.
///
/// While building its 8-colour fallback table, blessed matched every palette
/// colour against the first 8 entries only, and cached those results. As a
/// result, a hex colour that exactly equals any palette entry resolves to the
/// nearest of the 8 basic colours: `#ffffff` gives 7, not 15. vtop's users saw
/// exactly this, so vtop2 keeps it.
fn nearest(r: u8, g: u8, b: u8) -> u8 {
    if PALETTE.contains(&[r, g, b]) {
        nearest_in(&PALETTE[..8], [r, g, b])
    } else {
        nearest_in(&PALETTE[..], [r, g, b])
    }
}

/// Whether a hex colour resolves to its nearest palette entry. A colour that
/// exactly equals a palette entry does not (see [`nearest`]): it falls back to
/// one of the 8 basic colours, which surprises anyone writing a new theme.
#[cfg(test)]
pub fn resolves_to_nearest(colour: &str) -> bool {
    let [r, g, b] = hex_to_rgb(colour);
    nearest(r, g, b) == nearest_in(&PALETTE[..], [r, g, b])
}

/// The first entry of `palette` with the smallest weighted distance.
fn nearest_in(palette: &[[u8; 3]], rgb: [u8; 3]) -> u8 {
    let mut best = 0;
    let mut best_distance = i64::MAX;
    for (i, &entry) in palette.iter().enumerate() {
        let distance = colour_distance(rgb, entry);
        if distance == 0 {
            return i as u8;
        }
        if distance < best_distance {
            best_distance = distance;
            best = i as u8;
        }
    }
    best
}

fn colour_distance([r1, g1, b1]: [u8; 3], [r2, g2, b2]: [u8; 3]) -> i64 {
    let d = |weight: i64, a: u8, b: u8| (weight * (i64::from(a) - i64::from(b))).pow(2);
    d(30, r1, r2) + d(59, g1, g2) + d(11, b1, b2)
}

/// The xterm-256 palette as blessed seeded it.
static PALETTE: LazyLock<[[u8; 3]; 256]> = LazyLock::new(|| {
    const BASIC: [u32; 16] = [
        0x000000, 0xcd0000, 0x00cd00, 0xcdcd00, 0x0000ee, 0xcd00cd, 0x00cdcd, 0xe5e5e5, 0x7f7f7f,
        0xff0000, 0x00ff00, 0xffff00, 0x5c5cff, 0xff00ff, 0x00ffff, 0xffffff,
    ];
    let mut palette = [[0u8; 3]; 256];
    for (i, rgb) in BASIC.iter().enumerate() {
        palette[i] = [(rgb >> 16) as u8, (rgb >> 8) as u8, *rgb as u8];
    }
    let level = |n: usize| if n == 0 { 0 } else { (n * 40 + 55) as u8 };
    for r in 0..6 {
        for g in 0..6 {
            for b in 0..6 {
                palette[16 + r * 36 + g * 6 + b] = [level(r), level(g), level(b)];
            }
        }
    }
    for g in 0..24 {
        let l = (g * 10 + 8) as u8;
        palette[232 + g] = [l, l, l];
    }
    palette
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_defaults() {
        assert_eq!(convert("fg"), TermColour::Default);
        assert_eq!(convert("bg"), TermColour::Default);
        assert_eq!(convert("white"), TermColour::Indexed(7));
        assert_eq!(convert("light-blue"), TermColour::Indexed(12));
        assert_eq!(convert("Red"), TermColour::Default); // names are case-sensitive
        assert_eq!(convert("purple"), TermColour::Default);
    }

    #[test]
    fn hex_snaps_to_the_nearest_palette_entry() {
        assert_eq!(convert("#a537fd"), TermColour::Indexed(135)); // parallax
        assert_eq!(convert("#000000"), TermColour::Indexed(0));
        assert_eq!(convert("#abc"), convert("#aabbcc"));
        assert_eq!(convert("#zzzzzz"), TermColour::Indexed(0)); // NaN → 0
    }

    #[test]
    fn exact_palette_colours_fall_back_to_the_basic_eight() {
        assert_eq!(convert("#ffffff"), TermColour::Indexed(7));
        assert_eq!(convert("#0000ff"), TermColour::Indexed(4)); // palette 21
        assert_eq!(convert("#fffffe"), TermColour::Indexed(15)); // not in the palette
        assert!(!resolves_to_nearest("#ffffff"));
        assert!(resolves_to_nearest("#fffffe"));
        assert!(resolves_to_nearest("#000000")); // black is basic either way
    }

    #[test]
    fn palette_matches_xterm() {
        assert_eq!(PALETTE[16], [0, 0, 0]);
        assert_eq!(PALETTE[21], [0, 0, 255]);
        assert_eq!(PALETTE[231], [255, 255, 255]);
        assert_eq!(PALETTE[232], [8, 8, 8]);
        assert_eq!(PALETTE[255], [238, 238, 238]);
    }
}

/// Compares against output of blessed's own `colors.convert`, generated by
/// `tools/reference/colour.js` into `tests/fixtures/colour.json`.
#[cfg(test)]
mod reference_tests {
    use super::*;

    const FIXTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/colour.json"
    ));

    #[test]
    fn matches_blessed_convert() {
        let fixtures: Vec<(String, u16)> = serde_json::from_str(FIXTURES).unwrap();
        assert!(fixtures.len() > 4000);
        for (input, expected) in fixtures {
            let expected = match expected {
                0x1ff => TermColour::Default,
                i => TermColour::Indexed(i as u8),
            };
            assert_eq!(convert(&input), expected, "convert({input:?})");
        }
    }
}

//! The help popup (`?`): every key, in one centred box. Not in vtop.

/// (keys, what they do), top to bottom.
pub const LINES: [(&str, &str); 16] = [
    ("↑ ↓", "Move"),
    ("← → Home End", "Jump to the top / bottom"),
    ("PgUp PgDn", "Page up / down"),
    ("Ctrl+U Ctrl+D", "Half a page up / down"),
    ("Ctrl+B Ctrl+F", "Page up / down"),
    ("a–z 0–9", "Find a process by its first letter"),
    ("Enter", "Process details"),
    ("[ ]", "Sort by CPU / memory"),
    ("⌫⌫", "Kill the selected process group"),
    ("|", "Pause / resume the process list"),
    ("- +", "Zoom the charts out / in"),
    ("Tab", "Overview full screen / back"),
    ("\\", "Choose a theme"),
    ("?", "This help"),
    (". F1", "About vtop2"),
    ("q Esc", "Quit"),
];

/// Characters before the descriptions: the widest keys plus a gap.
pub const KEY_WIDTH: usize = 16;

/// The close button under the list.
pub const CLOSE: (&str, &str) = ("Esc", "Close");

/// Where the popup sits: centred, clipped to the screen. Returns (left, top,
/// width, height), borders included.
pub fn area(cols: u16, rows: u16) -> (i32, i32, i32, i32) {
    let (cols, rows) = (i32::from(cols), i32::from(rows));
    let widest = LINES
        .iter()
        .map(|(_, text)| text.chars().count())
        .max()
        .unwrap_or(0);
    // Border, a space, keys, description, a space, border.
    let width = (KEY_WIDTH + widest + 4) as i32;
    // The lines, a blank line, the button, and the borders.
    let height = LINES.len() as i32 + 4;
    let (width, height) = (width.min(cols), height.min(rows));
    (
        ((cols - width) / 2).max(0),
        ((rows - height) / 2).max(0),
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centred_and_clipped() {
        assert_eq!(area(80, 24), (13, 2, 54, 20));
        assert_eq!(area(40, 10), (0, 0, 40, 10));
    }
}

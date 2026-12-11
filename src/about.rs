//! The About popup (`.` or `F1`): what the running vtop2 is, in one centred box.
//! Not in vtop.

/// The author, as in NOTICE.
const AUTHOR: &str = "Võ Quang Hoà";

/// The popup's width, borders included.
const WIDTH: usize = 42;

/// The text between a border and its space on each side.
const TEXT_WIDTH: usize = WIDTH - 4;

/// The popup's text, top to bottom. All but the author comes from Cargo.toml.
pub fn lines() -> Vec<String> {
    let website = env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://");
    let mut lines = vec![format!("vtop2 {}", env!("CARGO_PKG_VERSION"))];
    lines.extend(wrap(env!("CARGO_PKG_DESCRIPTION"), TEXT_WIDTH));
    lines.push(String::new());
    lines.push(format!("Author    {AUTHOR}"));
    lines.push(format!("License   {}", env!("CARGO_PKG_LICENSE")));
    lines.push(format!("Website   {website}"));
    lines
}

/// Breaks `text` between words into lines of at most `width` characters.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// Where the popup sits: centred, clipped to the screen. Returns (left, top,
/// width, height), borders included.
pub fn area(cols: u16, rows: u16) -> (i32, i32, i32, i32) {
    let (cols, rows) = (i32::from(cols), i32::from(rows));
    // The lines, a blank line, the button, and the borders.
    let height = lines().len() as i32 + 4;
    let (width, height) = ((WIDTH as i32).min(cols), height.min(rows));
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
    fn every_line_fits() {
        for line in lines() {
            assert!(line.chars().count() <= TEXT_WIDTH, "{line}");
        }
    }

    #[test]
    fn wraps_between_words() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    }

    #[test]
    fn centred_and_clipped() {
        let height = lines().len() as i32 + 4;
        assert_eq!(area(80, 24), (19, (24 - height) / 2, 42, height));
        assert_eq!(area(30, 8), (0, 0, 30, 8));
    }
}

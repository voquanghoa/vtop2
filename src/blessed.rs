//! The parts of blessed 0.1.81 that vtop's screen relies on, ported so that
//! vtop2 lays out and paints every cell the way vtop did.
//!
//! The port covers content tags (`{bold}`, `{white-fg}`, …), word wrapping,
//! `{|}` alignment, SGR attribute tracking, borders, labels and list items.
//! It follows blessed's algorithms line by line, quirks included (for example
//! how a newline right after a full line is skipped), and is checked against
//! whole screens rendered by the original code (tools/reference/screen.js).
//!
//! blessed is MIT-licensed, © 2013-2015 Christopher Jeffrey and contributors
//! (see NOTICE).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::colour::TermColour;

/// A cell's attributes, as blessed packed them into one number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Attr {
    pub bold: bool,
    pub fg: TermColour,
    pub bg: TermColour,
}

impl Attr {
    pub fn fg(fg: TermColour) -> Self {
        Attr {
            fg,
            ..Attr::default()
        }
    }

    /// blessed's packed form: `flags << 18 | fg << 9 | bg`, with 0x1ff for the
    /// terminal default colour.
    #[cfg(test)]
    pub fn packed(self) -> u32 {
        let code = |c: TermColour| match c {
            TermColour::Default => 0x1ff,
            TermColour::Indexed(i) => u32::from(i),
        };
        (u32::from(self.bold) << 18) | (code(self.fg) << 9) | code(self.bg)
    }

    pub fn to_style(self) -> Style {
        let style = Style::default()
            .fg(self.fg.to_ratatui())
            .bg(self.bg.to_ratatui());
        if self.bold {
            style.add_modifier(Modifier::BOLD)
        } else {
            style.remove_modifier(Modifier::BOLD)
        }
    }

    /// blessed's `screen.attrCode`: applies one SGR sequence (`\x1b[…m`).
    /// Codes that reset a colour go back to the element's own colour (`default`),
    /// not to the terminal's.
    fn apply_sgr(self, params: &str, default: Attr) -> Attr {
        let codes: Vec<u32> = if params.is_empty() {
            vec![0]
        } else {
            params.split(';').map(|p| p.parse().unwrap_or(0)).collect()
        };
        let mut attr = self;
        let mut i = 0;
        while i < codes.len() {
            match codes[i] {
                0 => attr = default,
                1 => attr.bold = true,
                22 => attr.bold = default.bold,
                c @ 30..=37 => attr.fg = TermColour::Indexed((c - 30) as u8),
                39 => attr.fg = default.fg,
                c @ 40..=47 => attr.bg = TermColour::Indexed((c - 40) as u8),
                49 => attr.bg = default.bg,
                c @ 90..=97 => attr.fg = TermColour::Indexed((c - 90 + 8) as u8),
                c @ 100..=107 => attr.bg = TermColour::Indexed((c - 100 + 8) as u8),
                38 | 48 if codes.get(i + 1) == Some(&5) => {
                    let colour = TermColour::Indexed(codes.get(i + 2).copied().unwrap_or(0) as u8);
                    if codes[i] == 38 {
                        attr.fg = colour;
                    } else {
                        attr.bg = colour;
                    }
                    i += 2;
                }
                _ => {}
            }
            i += 1;
        }
        attr
    }
}

/// The SGR sequence blessed's `program._attr` emits for a tag, or `None` for
/// a tag it does not know (which then stays in the text literally).
fn tag_sgr(param: &str, on: bool) -> Option<String> {
    if param == "bold" {
        return Some(if on { "\x1b[1m" } else { "\x1b[22m" }.to_owned());
    }
    let (name, ground) = param.rsplit_once(' ')?;
    let base = match name {
        "black" => 0,
        "red" => 1,
        "green" => 2,
        "yellow" => 3,
        "blue" => 4,
        "magenta" => 5,
        "cyan" => 6,
        "white" => 7,
        _ => return None,
    };
    let (on_code, off_code) = match ground {
        "fg" => (30 + base, 39),
        "bg" => (40 + base, 49),
        _ => return None,
    };
    Some(format!("\x1b[{}m", if on { on_code } else { off_code }))
}

/// blessed's `_parseTags`: turns `{tag}` / `{/tag}` into SGR sequences.
/// Only the tags vtop uses are known: bold and the eight basic colours.
pub fn parse_tags(text: &str) -> String {
    let mut out = String::new();
    let mut stacks: [Vec<String>; 3] = [Vec::new(), Vec::new(), Vec::new()]; // bg, fg, flags
    let mut rest = text;
    while !rest.is_empty() {
        let Some(open) = rest.find('{') else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let tag = rest[1..]
            .find('}')
            .map(|end| &rest[..end + 2])
            .filter(|tag| {
                let inner = tag[1..tag.len() - 1].trim_start_matches('/');
                inner
                    .chars()
                    .all(|c| c.is_alphanumeric() || "_-,;!#".contains(c))
            });
        let Some(tag) = tag else {
            out.push('{');
            rest = &rest[1..];
            continue;
        };
        rest = &rest[tag.len()..];
        let slash = tag.starts_with("{/");
        let param = tag[if slash { 2 } else { 1 }..tag.len() - 1].replace('-', " ");
        let stack = if param.ends_with(" bg") {
            0
        } else if param.ends_with(" fg") {
            1
        } else {
            2
        };
        if param.is_empty() {
            if slash {
                out.push_str("\x1b[m");
                stacks.iter_mut().for_each(Vec::clear);
            } else {
                out.push_str(tag);
            }
            continue;
        }
        match tag_sgr(&param, !slash) {
            None => out.push_str(tag),
            Some(sgr) if slash => {
                stacks[stack].pop();
                match stacks[stack].last() {
                    Some(previous) => out.push_str(&tag_sgr(previous, true).unwrap_or_default()),
                    None => out.push_str(&sgr),
                }
            }
            Some(sgr) => {
                stacks[stack].push(param);
                out.push_str(&sgr);
            }
        }
    }
    out
}

/// Text alignment within an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

fn strip_sgr(line: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if let Some(len) = sgr_len(line, i) {
            i += len;
        } else {
            out.push(line[i]);
            i += 1;
        }
    }
    out
}

/// Length of an SGR sequence (`\x1b[` digits/semicolons `m`) starting at `i`.
fn sgr_len(line: &[char], i: usize) -> Option<usize> {
    if line.get(i) != Some(&'\x1b') || line.get(i + 1) != Some(&'[') {
        return None;
    }
    let mut j = i + 2;
    while line.get(j).is_some_and(|c| c.is_ascii_digit() || *c == ';') {
        j += 1;
    }
    (line.get(j) == Some(&'m')).then_some(j + 1 - i)
}

/// blessed's `_align`.
fn align_line(line: Vec<char>, width: usize, align: Align, shrink: bool) -> Vec<char> {
    let clean = strip_sgr(&line);
    let len = clean.len();
    let mut space = width as isize - len as isize;
    if shrink {
        space = 0;
    }
    if len == 0 || space < 0 {
        return line;
    }
    let pad = |n: usize| std::iter::repeat_n(' ', n);
    match align {
        Align::Center => {
            let half = (space / 2) as usize;
            pad(half).chain(line).chain(pad(half)).collect()
        }
        Align::Right => pad(space as usize).chain(line).collect(),
        Align::Left => {
            let marker = ['{', '|', '}'];
            let split = |l: &[char]| l.windows(3).position(|w| w == marker);
            let (Some(at), Some(clean_at)) = (split(&line), split(&clean)) else {
                return line;
            };
            // `split('{|}')` keeps only the first two parts.
            let right_end =
                |l: &[char], from: usize| split(&l[from..]).map_or(l.len(), |p| from + p);
            let right_len = right_end(&clean, clean_at + 3) - (clean_at + 3);
            let fill = (width as isize - clean_at as isize - right_len as isize).max(0) as usize;
            let right = &line[at + 3..right_end(&line, at + 3)];
            line[..at]
                .iter()
                .copied()
                .chain(pad(fill))
                .chain(right.iter().copied())
                .collect()
        }
    }
}

/// blessed's `_wrapContent` without full-Unicode support (vtop's setting):
/// splits on newlines, then wraps long lines at `width`, preferring to break
/// after a space within the last ten characters.
pub fn wrap_content(content: &str, width: usize, align: Align, shrink: bool) -> Vec<Vec<char>> {
    if content.is_empty() {
        return vec![Vec::new()];
    }
    let mut out: Vec<Vec<char>> = Vec::new();
    'main: for line in content.split('\n') {
        let mut line: Vec<char> = line.chars().collect();
        // The raw length (escapes included) decides whether to look for a
        // break; the break itself is placed by visible characters.
        while line.len() > width {
            let mut i = 0;
            let mut total = 0;
            while i < line.len() {
                while line.get(i) == Some(&'\x1b') {
                    while i < line.len() {
                        let c = line[i];
                        i += 1;
                        if c == 'm' {
                            break;
                        }
                    }
                }
                if i >= line.len() {
                    break;
                }
                total += 1;
                if total == width {
                    i += 1;
                    // Try to break after a space within the last ten characters.
                    if i != line.len() {
                        let mut j = i;
                        while j + 10 > i && j > 0 {
                            j -= 1;
                            if line[j] == ' ' {
                                break;
                            }
                        }
                        if line.get(j) == Some(&' ') {
                            i = j + 1;
                        }
                    }
                    break;
                }
                i += 1;
            }
            let i = i.min(line.len());
            let rest = line.split_off(i);
            out.push(align_line(line, width, align, shrink));
            line = rest;
            if line.is_empty() {
                continue 'main;
            }
            // A leftover that is only escape codes joins the previous line.
            if is_only_sgr(&line) {
                out.last_mut().expect("a line was just pushed").extend(line);
                continue 'main;
            }
        }
        out.push(align_line(line, width, align, shrink));
    }
    out
}

fn is_only_sgr(line: &[char]) -> bool {
    let mut i = 0;
    while i < line.len() {
        match sgr_len(line, i) {
            Some(len) => i += len,
            None => return false,
        }
    }
    true
}

/// The terminal grid blessed draws into.
pub struct Screen {
    pub width: i32,
    pub height: i32,
    cells: Vec<(Attr, char)>,
}

impl Screen {
    pub fn new(width: u16, height: u16) -> Self {
        let (width, height) = (i32::from(width), i32::from(height));
        Screen {
            width,
            height,
            cells: vec![(Attr::default(), ' '); (width * height) as usize],
        }
    }

    #[cfg(test)]
    pub fn get(&self, x: i32, y: i32) -> Option<(Attr, char)> {
        self.index(x, y).map(|i| self.cells[i])
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| (y * self.width + x) as usize)
    }

    /// Writes one cell; outside the screen it does nothing.
    pub fn set(&mut self, x: i32, y: i32, attr: Attr, ch: char) {
        if let Some(i) = self.index(x, y) {
            self.cells[i] = (attr, ch);
        }
    }

    /// Copies the grid into a ratatui buffer whose area starts at `area`.
    pub fn paint(&self, buffer: &mut Buffer, area: Rect) {
        for y in 0..self.height.min(i32::from(area.height)) {
            for x in 0..self.width.min(i32::from(area.width)) {
                let (attr, ch) = self.cells[(y * self.width + x) as usize];
                let cell = &mut buffer[(area.x + x as u16, area.y + y as u16)];
                cell.set_char(ch);
                cell.set_style(attr.to_style());
            }
        }
    }
}

/// The box-drawing characters of a border. blessed only drew `Light`; the
/// others mark the Focused Panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lines {
    #[default]
    Light,
    Heavy,
}

impl Lines {
    /// Top-left, top-right, bottom-left, bottom-right, horizontal, vertical.
    fn chars(self) -> [char; 6] {
        match self {
            Lines::Light => ['┌', '┐', '└', '┘', '─', '│'],
            Lines::Heavy => ['┏', '┓', '┗', '┛', '━', '┃'],
        }
    }
}

/// One blessed element, positioned in absolute screen coordinates.
#[derive(Debug, Clone, Default)]
pub struct Element {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    /// The element's own attribute (`style`); content colour resets return here.
    pub style: Attr,
    /// A `line` border in this attribute.
    pub border: Option<Attr>,
    /// Which box-drawing characters the border uses.
    pub lines: Lines,
    /// Content with blessed tags.
    pub content: String,
    pub align: Align,
    /// Width (and height) follow the content.
    pub shrink: bool,
}

impl Element {
    fn has_border(&self) -> bool {
        self.border.is_some()
    }

    /// blessed's `parseContent` + `render` for this element.
    pub fn render(&self, screen: &mut Screen) {
        let inset = if self.has_border() { 2 } else { 0 };
        let (mut xi, mut yi) = (self.left, self.top);
        let content = parse_tags(&self.content);
        let (mut xl, mut yl);
        let lines;
        if self.shrink {
            let available = (screen.width - self.left).max(0) as usize;
            lines = wrap_content(
                &content,
                available.saturating_sub(inset as usize),
                self.align,
                true,
            );
            let widest = lines.iter().map(|l| strip_sgr(l).len()).max().unwrap_or(0) as i32;
            xl = xi + widest + inset;
            yl = yi
                + if self.height > 0 {
                    self.height
                } else {
                    lines.len() as i32 + inset
                };
        } else {
            lines = wrap_content(
                &content,
                (self.width - inset).max(0) as usize,
                self.align,
                false,
            );
            xl = xi + self.width;
            yl = yi + self.height;
        }
        if xl - xi <= 0 || yl - yi <= 0 {
            return;
        }

        let pcontent: Vec<char> = lines.join(&'\n');
        let dattr = self.style;
        let mut attr = dattr;
        if self.has_border() {
            xi += 1;
            xl -= 1;
            yi += 1;
            yl -= 1;
        }

        let mut ci = 0usize;
        let next = |ci: &mut usize| {
            let ch = pcontent.get(*ci).copied();
            *ci += 1;
            ch
        };
        let mut y = yi;
        while y < yl {
            if y < 0 || y >= screen.height {
                if y >= screen.height {
                    break;
                }
                y += 1;
                continue;
            }
            let mut x = xi;
            while x < xl {
                if x < 0 || x >= screen.width {
                    if x >= screen.width {
                        break;
                    }
                    x += 1;
                    continue;
                }
                let mut ch = next(&mut ci).unwrap_or(' ');
                while ch == '\x1b' {
                    match sgr_len(&pcontent, ci - 1) {
                        Some(len) => {
                            let params: String =
                                pcontent[ci + 1..ci - 1 + len - 1].iter().collect();
                            ci += len - 1;
                            attr = attr.apply_sgr(&params, dattr);
                            ch = next(&mut ci).unwrap_or(' ');
                        }
                        None => break,
                    }
                }
                if ch == '\t' {
                    ch = ' ';
                }
                if ch == '\n' {
                    // A newline right after a line that filled the row has
                    // already been "counted": skip it.
                    let previous_is_newline = ci >= 2 && pcontent.get(ci - 2) == Some(&'\n');
                    if x == xi && y != yi && !previous_is_newline {
                        continue;
                    }
                    while x < xl && x < screen.width {
                        screen.set(x, y, attr, ' ');
                        x += 1;
                    }
                    continue;
                }
                screen.set(x, y, attr, ch);
                x += 1;
            }
            y += 1;
        }

        if let Some(battr) = self.border {
            let [tl, tr, bl, br, h, v] = self.lines.chars();
            let (xi, xl, yi, yl) = (xi - 1, xl + 1, yi - 1, yl + 1);
            for x in xi..xl {
                let (top, bottom) = if x == xi {
                    (tl, bl)
                } else if x == xl - 1 {
                    (tr, br)
                } else {
                    (h, h)
                };
                screen.set(x, yi, battr, top);
                screen.set(x, yl - 1, battr, bottom);
            }
            for y in yi + 1..yl - 1 {
                screen.set(xi, y, battr, v);
                screen.set(xl - 1, y, battr, v);
            }
        }
    }

    /// A label on this element's top border, as `setLabel` placed it.
    pub fn label(&self, text: &str) -> Element {
        Element {
            left: self.left + 2,
            top: self.top,
            content: text.to_owned(),
            shrink: true,
            height: 1,
            ..Element::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_become_sgr_and_unknown_tags_stay() {
        assert_eq!(parse_tags("{bold}a{/bold}"), "\x1b[1ma\x1b[22m");
        assert_eq!(parse_tags("{white-fg}a{/white-fg}"), "\x1b[37ma\x1b[39m");
        assert_eq!(parse_tags("x{|}y"), "x{|}y");
        assert_eq!(parse_tags("{nope}"), "{nope}");
    }

    #[test]
    fn wrap_breaks_after_a_space_near_the_end() {
        let lines: Vec<String> = wrap_content("aaa bbb ccc", 6, Align::Left, false)
            .into_iter()
            .map(|l| l.into_iter().collect())
            .collect();
        assert_eq!(lines, vec!["aaa ", "bbb ", "ccc"]);
    }

    #[test]
    fn pipe_tag_pushes_the_right_part_to_the_edge() {
        let line: String = wrap_content("ab{|}cd", 8, Align::Left, false)[0]
            .iter()
            .collect();
        assert_eq!(line, "ab    cd");
    }
}

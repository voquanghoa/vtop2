//! Process List text: a port of vtop's `drawTable`.

/// vtop's columns, left to right.
pub const COLUMNS: [&str; 4] = ["Command", "CPU %", "Count", "Memory %"];

/// The narrowest the Command column may get before a column is dropped.
const MINIMUM_WIDTH: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The header row, with blessed tags (`{bold}…{/bold}\n`).
    pub title: String,
    /// One line per row, exactly `width` characters long.
    pub body: Vec<String>,
    /// Width of the Command column, which `dd` reads the group name from.
    pub command_width: usize,
    /// Each shown column's character span in a row, left to right.
    pub spans: Vec<std::ops::Range<usize>>,
}

/// Lays out `rows` (one value per title) in `width` characters under
/// `titles` (vtop's [`COLUMNS`] plus vtop2's sort arrow, and in the full
/// screen Process List more columns). Every column but Command (the first)
/// is as wide as its title, or `min_widths` if wider, plus padding, and
/// Command takes the rest. While Command would be narrower than 12, the
/// right-most remaining column is dropped.
pub fn draw_table<R: AsRef<[String]>>(
    rows: &[R],
    width: usize,
    titles: &[String],
    min_widths: &[usize],
) -> Table {
    let padding = if width > 80 {
        3
    } else if width > 50 {
        2
    } else {
        1
    };

    // vtop worked on the reversed column list, shifting off its front (the
    // right-most column) until Command was wide enough.
    let mut shown = titles.len();
    let lengths = loop {
        let mut lengths = vec![0usize; titles.len()];
        let mut used = 0usize;
        let mut command = 0isize;
        for column in (0..shown).rev() {
            if column == 0 {
                command = width as isize - used as isize;
                lengths[0] = command.max(0) as usize;
                used = (used as isize + command) as usize;
            } else {
                let min = min_widths.get(column).copied().unwrap_or(0);
                lengths[column] = titles[column].chars().count().max(min) + padding;
                used += lengths[column];
            }
        }
        if command < MINIMUM_WIDTH as isize && shown > 1 {
            shown -= 1;
        } else {
            break lengths;
        }
    };

    let cell = |text: &str, length: usize| -> String {
        let text = format!(" {text}");
        let pad = length.saturating_sub(text.chars().count());
        format!("{text}{}", " ".repeat(pad))
    };

    let mut title = String::from("{bold}");
    for column in 0..shown {
        // The header is padded but never cut.
        title.push_str(&cell(&titles[column], lengths[column]));
    }
    title.push_str("{/bold}\n");

    let body = rows
        .iter()
        .map(|row| {
            let row = row.as_ref();
            (0..shown)
                .map(|column| {
                    cell(&row[column], lengths[column])
                        .chars()
                        .take(lengths[column])
                        .collect::<String>()
                })
                .collect()
        })
        .collect();

    let mut spans = Vec::new();
    let mut start = 0;
    for length in &lengths[..shown] {
        spans.push(start..start + length);
        start += length;
    }
    Table {
        title,
        body,
        command_width: lengths[0],
        spans,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles() -> [String; 4] {
        COLUMNS.map(String::from)
    }

    fn row(command: &str) -> [String; 4] {
        [command.into(), "12.5".into(), "31".into(), "28.4".into()]
    }

    #[test]
    fn all_columns_fit_on_a_wide_table() {
        let table = draw_table(&[row("Google Chrome Helper")], 37, &titles(), &[]);
        assert_eq!(
            table.title,
            "{bold} Command         CPU % Count Memory %{/bold}\n"
        );
        assert_eq!(
            table.body,
            vec![" Google Chrome H 12.5  31    28.4     "[..37].to_owned()]
        );
        assert_eq!(table.command_width, 16);
    }

    #[test]
    fn narrow_tables_drop_columns_from_the_right() {
        let table = draw_table(&[row("Google Chrome")], 20, &titles(), &[]);
        assert_eq!(table.title, "{bold} Command       CPU %{/bold}\n");
        assert_eq!(table.body, vec![" Google Chrome 12.5 ".to_owned()]);
    }

    #[test]
    fn padding_grows_with_width() {
        let table = draw_table::<[String; 4]>(&[], 81, &titles(), &[]);
        assert!(table.title.contains(" CPU %   "));
    }
}

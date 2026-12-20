//! CPU Chart / Memory Chart rendering: a port of vtop's `drawChart`.
//!
//! The drawing loop deliberately mirrors the original line by line, quirks
//! included (see docs/adr/0002-own-braille-canvas.md). It is checked against
//! fixtures generated from the original JavaScript (tools/reference/chart.js).

use std::collections::VecDeque;

use crate::braille::BrailleCanvas;

/// How many Samples a chart remembers, as in vtop.
pub const SAMPLES_TO_KEEP: usize = 5000;

/// The Samples recorded for one chart, keyed by draw-tick position.
///
/// Positions are contiguous: once a sensor has produced its first Sample,
/// every draw tick records one.
#[derive(Debug, Default, Clone)]
pub struct History {
    first: u64,
    samples: VecDeque<u8>,
}

impl History {
    /// Records `sample` (0–100) at draw-tick `position`, forgetting the oldest
    /// Sample once more than [`SAMPLES_TO_KEEP`] are held.
    pub fn record(&mut self, position: u64, sample: u8) {
        if self.samples.is_empty() {
            self.first = position;
        }
        debug_assert_eq!(position, self.first + self.samples.len() as u64);
        self.samples.push_back(sample);
        if self.samples.len() > SAMPLES_TO_KEEP {
            self.samples.pop_front();
            self.first += 1;
        }
    }

    fn last_position(&self) -> Option<u64> {
        (!self.samples.is_empty()).then(|| self.first + self.samples.len() as u64 - 1)
    }

    fn get(&self, position: u64) -> Option<u8> {
        let offset = usize::try_from(position.checked_sub(self.first)?).ok()?;
        self.samples.get(offset).copied()
    }

    fn iter(&self) -> impl Iterator<Item = (u64, u8)> + '_ {
        (self.first..).zip(self.samples.iter().copied())
    }
}

/// Columns per Sample in one chart: 1/8, 1/4, 1/2, 1, 2, 4 or 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ZoomLevel {
    /// The Zoom Level is `2^exponent`, with `exponent` in `-3..=3`.
    exponent: i8,
}

impl ZoomLevel {
    const MIN_EXPONENT: i8 = -3;
    const MAX_EXPONENT: i8 = 3;

    pub fn scale(self) -> f64 {
        2f64.powi(i32::from(self.exponent))
    }

    /// The Zoom Level whose scale is exactly `scale`, as saved in the config.
    pub fn from_scale(scale: f64) -> Option<Self> {
        (Self::MIN_EXPONENT..=Self::MAX_EXPONENT)
            .map(|exponent| Self { exponent })
            .find(|zoom| zoom.scale() == scale)
    }

    /// `←` / `h`: doubles the scale, up to 8.
    pub fn zoom_in(&mut self) {
        self.exponent = (self.exponent + 1).min(Self::MAX_EXPONENT);
    }

    /// `→` / `l`: halves the scale, down to 1/8.
    pub fn zoom_out(&mut self) {
        self.exponent = (self.exponent - 1).max(Self::MIN_EXPONENT);
    }
}

/// A rendered chart: braille rows plus the current-value label.
///
/// As in vtop, the label replaces the last four cells of the first row, so
/// `rows[0]` is already shortened and `percent` goes after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartFrame {
    pub rows: Vec<String>,
    /// The latest Sample, right-aligned to three characters, plus `%`.
    pub percent: String,
}

/// Draws `history` onto a canvas of `width × height` dots.
///
/// Returns `None` until the first Sample has been recorded, when vtop drew
/// nothing.
pub fn render(
    history: &History,
    zoom: ZoomLevel,
    width: usize,
    height: usize,
) -> Option<ChartFrame> {
    let position = history.last_position()?;
    let current = history.get(position)?;

    let mut canvas = BrailleCanvas::new(width, height);
    let w = canvas.width() as f64;
    let h = canvas.height() as f64;
    let scale = zoom.scale();
    // In vtop `values` was a sparse array with its highest index at `position`.
    let values_length = position as f64 + 1.0;
    let compute_value = |sample: u8| h - (((h + 1.0) / 100.0) * f64::from(sample)).floor() - 1.0;
    // Columns one Sample can touch: `x` alone, or `x .. x + scale` when zoomed in.
    let reach = if scale > 1.0 { scale - 1.0 } else { 0.0 };

    for (pos, sample) in history.iter() {
        let keep = scale >= 1.0 || pos % (1.0 / scale) as u64 == 0;
        if !keep {
            continue;
        }
        let p = pos as f64 + (w - values_length);
        let x = p * scale + (1.0 - scale) * w;

        // Without a previous Sample, vtop's maths produced NaN and drew nothing.
        let Some(previous) = pos.checked_sub(1).and_then(|prev| history.get(prev)) else {
            continue;
        };
        // Skip Samples that cannot reach the canvas.
        if x >= w || x + reach < 0.0 {
            continue;
        }
        let current_y = compute_value(previous);

        // Top line.
        if p > 1.0 && current_y > 0.0 {
            canvas.set(x, current_y);
        }

        // Fill under the line.
        let mut y = current_y;
        while y < h {
            if scale > 1.0 && p > 0.0 && y > 0.0 {
                // Zoomed in: interpolate between this Sample and the next.
                let next_y = compute_value(sample);
                let diff = (next_y - current_y) / scale;
                let mut i = 0.0;
                while i < scale {
                    canvas.set(x + i, y + diff * i);
                    let mut j = y + diff * i;
                    while j < h {
                        canvas.set(x + i, j);
                        j += 1.0;
                    }
                    i += 1.0;
                }
            } else if scale <= 1.0 {
                canvas.set(x, y);
            }
            y += 1.0;
        }
    }

    let mut rows = canvas.rows();
    if let Some(first) = rows.first_mut() {
        *first = drop_last_four_like_vtop(first);
    }
    Some(ChartFrame {
        rows,
        percent: format!("{current:>3}%"),
    })
}

/// vtop's `row.slice(0, row.length - 4)`, including JavaScript's handling of
/// a negative end: on rows shorter than four cells it counts back from the end.
fn drop_last_four_like_vtop(row: &str) -> String {
    let len = row.chars().count() as isize;
    let end = len - 4;
    let end = if end < 0 { (len + end).max(0) } else { end };
    row.chars().take(end as usize).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_level_is_clamped_between_one_eighth_and_eight() {
        let mut zoom = ZoomLevel::default();
        assert_eq!(zoom.scale(), 1.0);
        for _ in 0..10 {
            zoom.zoom_in();
        }
        assert_eq!(zoom.scale(), 8.0);
        for _ in 0..10 {
            zoom.zoom_out();
        }
        assert_eq!(zoom.scale(), 0.125);
    }

    #[test]
    fn history_keeps_the_last_5000_samples() {
        let mut history = History::default();
        for position in 1..=5003 {
            history.record(position, (position % 101) as u8);
        }
        assert_eq!(history.samples.len(), SAMPLES_TO_KEEP);
        assert_eq!(history.get(3), None);
        assert_eq!(history.get(4), Some(4));
        assert_eq!(history.last_position(), Some(5003));
    }

    #[test]
    fn nothing_is_drawn_before_the_first_sample() {
        assert_eq!(
            render(&History::default(), ZoomLevel::default(), 40, 16),
            None
        );
    }

    #[test]
    fn percent_label_is_right_aligned() {
        let mut history = History::default();
        history.record(1, 7);
        let frame = render(&history, ZoomLevel::default(), 40, 16).unwrap();
        assert_eq!(frame.percent, "  7%");
        assert_eq!(frame.rows[0].chars().count(), 20 - 4);
    }

    #[test]
    fn first_row_truncation_follows_javascript_slice() {
        assert_eq!(drop_last_four_like_vtop("abcdef"), "ab");
        assert_eq!(drop_last_four_like_vtop("abcd"), "");
        assert_eq!(drop_last_four_like_vtop("abc"), "ab");
        assert_eq!(drop_last_four_like_vtop("ab"), "");
        assert_eq!(drop_last_four_like_vtop(""), "");
    }
}

/// Compares against output of the original vtop code, generated by
/// `tools/reference/chart.js` into `tests/fixtures/chart.json`.
#[cfg(test)]
mod reference_tests {
    use super::*;
    use serde_json::Value;

    const FIXTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/chart.json"
    ));

    /// Rebuilds the blessed-tagged string vtop handed to `setContent`.
    fn to_vtop_markup(frame: &ChartFrame) -> String {
        let mut out = String::new();
        for (i, row) in frame.rows.iter().enumerate() {
            out.push_str(row);
            if i == 0 {
                out.push_str(&format!("{{white-fg}}{}{{/white-fg}}", frame.percent));
            }
            out.push('\n');
        }
        out
    }

    fn zoom_for(scale: f64) -> ZoomLevel {
        let mut zoom = ZoomLevel::default();
        while zoom.scale() < scale {
            zoom.zoom_in();
        }
        while zoom.scale() > scale {
            zoom.zoom_out();
        }
        zoom
    }

    #[test]
    fn matches_vtop_draw_chart() {
        let fixtures: Vec<Value> = serde_json::from_str(FIXTURES).unwrap();
        assert!(!fixtures.is_empty());
        for fixture in &fixtures {
            let name = fixture["name"].as_str().unwrap();
            let scale = fixture["scale"].as_f64().unwrap();
            let width = fixture["width"].as_u64().unwrap() as usize;
            let height = fixture["height"].as_u64().unwrap() as usize;
            let first = fixture["samples"]["first"].as_u64().unwrap();

            let mut history = History::default();
            for (offset, value) in fixture["samples"]["values"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                history.record(first + offset as u64, value.as_u64().unwrap() as u8);
            }
            assert_eq!(
                history.last_position(),
                fixture["position"].as_u64(),
                "{name} @ {scale}"
            );

            let frame = render(&history, zoom_for(scale), width, height).unwrap();
            let expected = fixture["output"].as_str().unwrap();
            assert_eq!(
                to_vtop_markup(&frame),
                expected,
                "scenario {name} at zoom {scale}"
            );
        }
    }
}

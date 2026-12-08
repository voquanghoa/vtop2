//! A drawille-style canvas: a grid of dots rendered as Unicode braille,
//! two dots wide and four dots tall per terminal cell.
//!
//! Ported from drawille 1.1.0 (the canvas library vtop used) so that the
//! charts come out dot-for-dot identical.

/// Bit for the dot at `[y % 4][x % 2]` inside a braille cell.
const DOT_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

pub struct BrailleCanvas {
    width: usize,
    height: usize,
    cells: Vec<u8>,
}

impl BrailleCanvas {
    /// Creates a canvas of `width × height` dots. As in drawille, the width is
    /// rounded down to a multiple of 2 and the height to a multiple of 4.
    pub fn new(width: usize, height: usize) -> Self {
        let width = width / 2 * 2;
        let height = height / 4 * 4;
        Self {
            width,
            height,
            cells: vec![0; width * height / 8],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Turns on the dot at `(x, y)`. Out-of-range coordinates are ignored and
    /// fractional ones are floored, as in drawille.
    pub fn set(&mut self, x: f64, y: f64) {
        let in_range = x >= 0.0 && x < self.width as f64 && y >= 0.0 && y < self.height as f64;
        if !in_range {
            return;
        }
        let (x, y) = (x.floor() as usize, y.floor() as usize);
        let index = x / 2 + self.width / 2 * (y / 4);
        self.cells[index] |= DOT_BITS[y % 4][x % 2];
    }

    /// One string per cell row, one char per cell column. Empty cells are spaces.
    pub fn rows(&self) -> Vec<String> {
        let columns = self.width / 2;
        if columns == 0 {
            return vec![String::new(); self.height / 4];
        }
        self.cells
            .chunks(columns)
            .map(|row| row.iter().map(|&bits| cell_char(bits)).collect())
            .collect()
    }
}

fn cell_char(bits: u8) -> char {
    if bits == 0 {
        ' '
    } else {
        char::from_u32(0x2800 + u32::from(bits)).expect("braille block is valid Unicode")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_is_rounded_down_like_drawille() {
        let canvas = BrailleCanvas::new(7, 10);
        assert_eq!((canvas.width(), canvas.height()), (6, 8));
        assert_eq!(canvas.rows(), vec!["   ", "   "]);
    }

    #[test]
    fn each_dot_maps_to_its_braille_bit() {
        let mut canvas = BrailleCanvas::new(2, 4);
        canvas.set(0.0, 0.0);
        assert_eq!(canvas.rows(), vec!["⠁"]);
        canvas.set(1.0, 3.0);
        assert_eq!(canvas.rows(), vec!["⢁"]);
        for y in 0..4 {
            for x in 0..2 {
                canvas.set(f64::from(x), f64::from(y));
            }
        }
        assert_eq!(canvas.rows(), vec!["⣿"]);
    }

    #[test]
    fn out_of_range_and_nan_are_ignored_fractions_floored() {
        let mut canvas = BrailleCanvas::new(4, 4);
        canvas.set(-0.5, 0.0);
        canvas.set(4.0, 0.0);
        canvas.set(0.0, 4.0);
        canvas.set(f64::NAN, 0.0);
        assert_eq!(canvas.rows(), vec!["  "]);
        canvas.set(3.9, 0.2);
        assert_eq!(canvas.rows(), vec![" ⠈"]);
    }
}

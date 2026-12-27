use crate::color::Color;

/// An ASCII character and its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Cell(u16);

impl Cell {
    pub const BLANK: Cell = Cell::new(b' ', Color::Default);

    pub const fn new(glyph: u8, color: Color) -> Self {
        Self((color as u16) << 8 | glyph as u16)
    }

    pub const fn glyph(self) -> u8 {
        self.0 as u8
    }

    /// The SGR code of the cell's [`Color`].
    pub const fn sgr(self) -> u8 {
        (self.0 >> 8) as u8
    }
}

/// A grid of cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    width: u16,
    height: u16,
    cells: Vec<Cell>,
}

impl Frame {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::BLANK; width as usize * height as usize],
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::BLANK);
    }

    pub fn rows(&self) -> impl DoubleEndedIterator<Item = &[Cell]> {
        self.cells.chunks_exact(self.width.max(1) as usize)
    }

    pub fn row_mut(&mut self, row: usize) -> &mut [Cell] {
        let width = self.width as usize;
        &mut self.cells[row * width..][..width]
    }

    /// Write ASCII text from the start of a row, cut off at the frame's edge.
    pub fn write_text(&mut self, row: usize, text: &str) {
        if row < self.height as usize {
            for (cell, glyph) in self.row_mut(row).iter_mut().zip(text.bytes()) {
                *cell = Cell::new(glyph, Color::Default);
            }
        }
    }

    /// The glyphs as newline-terminated rows, without color or trailing spaces.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for row in self.rows() {
            let row: String = row.iter().map(|cell| cell.glyph() as char).collect();
            text.push_str(row.trim_end());
            text.push('\n');
        }
        text
    }
}

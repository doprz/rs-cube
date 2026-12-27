use crate::{ansi_escape_code, color};
use std::io::{self, Write};

/// A grid of colored characters.
#[derive(Clone)]
pub struct Frame {
    pub width: u16,
    pub height: u16,
    pub glyphs: Vec<char>,
    pub colors: Vec<&'static str>,
}

impl Frame {
    pub fn new(width: u16, height: u16) -> Self {
        let area = width as usize * height as usize;
        Self {
            width,
            height,
            glyphs: vec![' '; area],
            colors: vec![color::RESET; area],
        }
    }

    pub fn clear(&mut self) {
        self.glyphs.fill(' ');
        self.colors.fill(color::RESET);
    }

    /// The glyphs as newline-terminated rows, without color or trailing spaces.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for row in self.glyphs.chunks(self.width as usize) {
            let row: String = row.iter().collect();
            text.push_str(row.trim_end());
            text.push('\n');
        }
        text
    }
}

/// Write the escape sequences that turn `prev` into `next` on screen.
pub fn write_diff(handle: &mut impl Write, prev: &Frame, next: &Frame) -> io::Result<()> {
    let mut prev_set_color = color::RESET;

    for index in 0..next.glyphs.len() {
        let val = next.glyphs[index];
        let color = next.colors[index];
        if val == prev.glyphs[index] && color == prev.colors[index] {
            continue;
        }

        let x = (index % next.width as usize) as u16;
        let y = (index / next.width as usize) as u16;
        let pos = ansi_escape_code::SetCursorPos(y + 1, x + 1);

        if color == prev_set_color {
            write!(handle, "{pos}{val}")?;
        } else {
            write!(handle, "{pos}{color}{val}")?;
            prev_set_color = color;
        }
    }
    Ok(())
}

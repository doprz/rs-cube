use crate::ansi;
use crate::frame::{Cell, Frame};

/// Unchanged cells to print again rather than skip with a cursor movement,
/// which takes at least as many bytes.
const MAX_GAP: usize = 4;
/// Cells compared at once when looking for changes.
const BLOCK: usize = 16;

/// Turns changes between frames into terminal output.
#[derive(Debug, Default)]
pub struct Encoder {
    out: Vec<u8>,
    /// SGR code last sent to the terminal.
    pen: Option<u8>,
}

impl Encoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes that turn `prev` into `next` on screen; empty if they are equal.
    ///
    /// Panics if the frames differ in size.
    pub fn encode(&mut self, prev: &Frame, next: &Frame) -> &[u8] {
        assert!((prev.width(), prev.height()) == (next.width(), next.height()));
        self.out.clear();
        self.out.extend_from_slice(ansi::BEGIN_SYNC.as_bytes());
        let empty = self.out.len();

        for (y, (prev, next)) in prev.rows().zip(next.rows()).enumerate() {
            if prev != next {
                self.row(y, prev, next);
            }
        }

        if self.out.len() == empty {
            return &[];
        }
        self.out.extend_from_slice(ansi::END_SYNC.as_bytes());
        &self.out
    }

    fn row(&mut self, y: usize, prev: &[Cell], next: &[Cell]) {
        // Column of the terminal's cursor, once it is on this row.
        let mut cursor = None;

        let blocks = prev.chunks(BLOCK).zip(next.chunks(BLOCK));
        for (block, (prev_block, next_block)) in blocks.enumerate() {
            if prev_block == next_block {
                continue;
            }
            for (i, (old, &cell)) in prev_block.iter().zip(next_block).enumerate() {
                if *old == cell {
                    continue;
                }
                let x = block * BLOCK + i;
                match cursor {
                    Some(from) => self.skip(&next[from..x]),
                    None => self.move_to(y, x),
                }
                self.print(cell);
                cursor = Some(x + 1);
            }
        }
    }

    fn move_to(&mut self, y: usize, x: usize) {
        self.out.extend_from_slice(b"\x1B[");
        self.number(y + 1);
        self.out.push(b';');
        self.number(x + 1);
        self.out.push(b'H');
    }

    /// Move the cursor right past cells that are already on screen.
    fn skip(&mut self, gap: &[Cell]) {
        let same_pen = |cell: &Cell| *cell == Cell::BLANK || Some(cell.sgr()) == self.pen;
        if gap.len() <= MAX_GAP && gap.iter().all(same_pen) {
            self.out.extend(gap.iter().map(|cell| cell.glyph()));
            return;
        }
        self.out.extend_from_slice(b"\x1B[");
        if gap.len() > 1 {
            self.number(gap.len());
        }
        self.out.push(b'C');
    }

    fn print(&mut self, cell: Cell) {
        // Foreground color makes no difference to a blank.
        if cell != Cell::BLANK && Some(cell.sgr()) != self.pen {
            let sgr = cell.sgr();
            self.pen = Some(sgr);
            self.out
                .extend_from_slice(&[0x1B, b'[', b'0' + sgr / 10, b'0' + sgr % 10, b'm']);
        }
        self.out.push(cell.glyph());
    }

    fn number(&mut self, n: usize) {
        if n >= 10 {
            self.number(n / 10);
        }
        self.out.push(b'0' + (n % 10) as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::render::{Angles, Renderer};

    /// The parts of a terminal that `Encoder` uses.
    struct Terminal {
        width: usize,
        cells: Vec<(u8, u8)>,
        x: usize,
        y: usize,
        sgr: u8,
    }

    impl Terminal {
        fn new(width: u16, height: u16) -> Self {
            Self {
                width: width as usize,
                cells: vec![(b' ', 0); width as usize * height as usize],
                x: 0,
                y: 0,
                sgr: 0,
            }
        }

        fn feed(&mut self, bytes: &[u8]) {
            let mut bytes = bytes.iter().copied();
            while let Some(byte) = bytes.next() {
                if byte != 0x1B {
                    assert!((b' '..=b'~').contains(&byte));
                    assert!(self.x < self.width, "printed past the last column");
                    self.cells[self.y * self.width + self.x] = (byte, self.sgr);
                    self.x += 1;
                    continue;
                }
                assert_eq!(bytes.next(), Some(b'['));
                let mut args = String::new();
                let command = loop {
                    match bytes.next().unwrap() {
                        b if b.is_ascii_alphabetic() => break b,
                        b => args.push(b as char),
                    }
                };
                match command {
                    b'H' => {
                        let (y, x) = args.split_once(';').unwrap();
                        self.y = y.parse::<usize>().unwrap() - 1;
                        self.x = x.parse::<usize>().unwrap() - 1;
                    }
                    b'C' => self.x += args.parse().unwrap_or(1),
                    b'm' => self.sgr = args.parse().unwrap(),
                    b'h' | b'l' => assert_eq!(args, "?2026"),
                    _ => panic!("unexpected command {}", command as char),
                }
            }
        }

        fn assert_shows(&self, frame: &Frame) {
            let cells = frame.rows().flatten();
            for (i, (&(glyph, sgr), cell)) in self.cells.iter().zip(cells).enumerate() {
                assert_eq!(glyph, cell.glyph(), "glyph at {i}");
                assert!(glyph == b' ' || sgr == cell.sgr(), "color at {i}");
            }
        }
    }

    #[test]
    fn terminal_shows_every_frame() {
        for (width, height) in [(80, 24), (200, 60), (13, 40), (1, 1)] {
            let renderer = Renderer::new(width, height, 2.0);
            let mut terminal = Terminal::new(width, height);
            let mut encoder = Encoder::new();
            let mut prev = Frame::new(width, height);
            let mut next = prev.clone();
            let mut angles = Angles::default();
            for i in 0..500 {
                angles.advance();
                renderer.render(&angles, &mut next);
                next.write_text(0, &format!("frame {i}"));
                terminal.feed(encoder.encode(&prev, &next));
                terminal.assert_shows(&next);
                std::mem::swap(&mut prev, &mut next);
            }
        }
    }

    #[test]
    fn terminal_shows_scattered_changes() {
        let mut random = 1_u32;
        let mut terminal = Terminal::new(50, 4);
        let mut encoder = Encoder::new();
        let mut prev = Frame::new(50, 4);
        for _ in 0..2_000 {
            let mut next = prev.clone();
            for _ in 0..12 {
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                let [a, b, c, _] = random.to_le_bytes();
                next.row_mut(a as usize % 4)[b as usize % 50] = match c % 4 {
                    0 => Cell::BLANK,
                    1 => Cell::new(b'#', Color::Red),
                    2 => Cell::new(b'#', Color::Black),
                    _ => Cell::new(b'.', Color::Red),
                };
            }
            terminal.feed(encoder.encode(&prev, &next));
            terminal.assert_shows(&next);
            prev = next;
        }
    }

    #[test]
    fn equal_frames_need_no_output() {
        let frame = Frame::new(80, 24);
        assert!(Encoder::new().encode(&frame, &frame).is_empty());
    }
}

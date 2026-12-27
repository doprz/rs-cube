//! Compares rendered frames with `tests/snapshots`.
//! Run with `UPDATE_SNAPSHOTS=1` to accept the current output.
use rs_cube::frame::{Cell, Frame};
use rs_cube::render::{Angles, Renderer};
use std::{env, fs, path::Path};

fn check(name: &str, width: u16, height: u16, steps: usize) {
    let mut angles = Angles::default();
    for _ in 0..steps {
        angles.advance();
    }
    let mut frame = Frame::new(width, height);
    Renderer::new(width, height, 2.0).render(&angles, &mut frame);
    let actual = frame.to_text();

    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"));
    if env::var_os("UPDATE_SNAPSHOTS").is_some() {
        fs::write(&path, &actual).unwrap();
    }
    let expected = fs::read_to_string(&path).unwrap();
    assert!(actual == expected, "{name} changed:\n{actual}");
}

#[test]
fn small() {
    check("80x24_step40", 80, 24, 40);
}

#[test]
fn large() {
    check("120x60_step100", 120, 60, 100);
}

/// 400 * 200 does not fit in a `u16`.
#[test]
fn more_than_u16_max_cells() {
    let mut frame = Frame::new(400, 200);
    Renderer::new(400, 200, 2.0).render(&Angles::default(), &mut frame);
    assert!(frame.rows().nth(100).unwrap()[200] != Cell::BLANK);
}

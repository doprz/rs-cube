//! Time and output size per frame. Run with `cargo bench`.
use rs_cube::frame::{write_diff, Frame};
use rs_cube::render::{Angles, Renderer};
use std::hint::black_box;
use std::time::{Duration, Instant};

const FRAMES: u32 = 2_000;

fn main() {
    println!(
        "{:>9} {:>11} {:>11} {:>12}",
        "size", "render", "encode", "bytes/frame"
    );
    for (width, height) in [(80, 24), (100, 50), (200, 60), (240, 100), (400, 200)] {
        let renderer = Renderer::new(width, height, 2.0);
        let mut frame = Frame::new(width, height);
        let mut prev = Frame::new(width, height);
        let mut angles = Angles::default();
        let mut out = Vec::new();
        let (mut render, mut encode) = (Duration::ZERO, Duration::ZERO);
        let mut bytes = 0;

        for _ in 0..FRAMES {
            angles.advance();
            std::mem::swap(&mut frame, &mut prev);
            let start = Instant::now();
            renderer.render(black_box(&angles), &mut frame);
            let rendered = Instant::now();
            out.clear();
            write_diff(&mut out, &prev, &frame).unwrap();
            encode += rendered.elapsed();
            render += rendered - start;
            bytes += black_box(&out).len();
        }

        println!(
            "{:>9} {:>9.2}us {:>9.2}us {:>12}",
            format!("{width}x{height}"),
            (render / FRAMES).as_nanos() as f64 / 1e3,
            (encode / FRAMES).as_nanos() as f64 / 1e3,
            bytes / FRAMES as usize
        );
    }
}

// Copyright (c) 2023 doprz
// SPDX-License-Identifier: MIT OR Apache-2.0
use clap::Parser;
use rs_cube::encode::Encoder;
use rs_cube::frame::Frame;
use rs_cube::render::{Angles, Renderer};
use rs_cube::term::{self, Screen, Size};
use std::io;
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Enable debug info
    #[arg(short, long)]
    debug: bool,

    /// Frames per second, or 0 for no limit
    #[arg(short, long, default_value_t = 60)]
    fps_limit: u32,

    /// Exit after this many frames
    #[arg(short = 'n', long)]
    frames: Option<u64>,
}

/// Totals over all frames so far.
#[derive(Default)]
struct Stats {
    frames: u64,
    bytes: u64,
    /// Time from the start of each frame to the start of the next.
    elapsed: Duration,
    /// The part of `elapsed` not spent sleeping.
    busy: Duration,
}

impl Stats {
    fn print(&self, size: Size) {
        let frames = self.frames.max(1) as f64;
        let average_us = |total: Duration| total.as_secs_f64() * 1e6 / frames;
        println!("Width: {} | Height: {}", size.width, size.height);
        println!("Frames: {}", self.frames);
        println!("Frame Average: {:.1}us", average_us(self.elapsed));
        println!("Busy Average: {:.1}us", average_us(self.busy));
        println!("FPS Average: {:.1}", fps(self.elapsed) * frames);
        println!("Bytes Average: {:.0}", self.bytes as f64 / frames);
    }
}

fn fps(frame: Duration) -> f64 {
    1.0 / frame.as_secs_f64().max(1e-9)
}

fn run(args: &Args, size: &mut Size, stats: &mut Stats) -> io::Result<()> {
    let screen = Screen::enter()?;
    let period = match args.fps_limit {
        0 => Duration::ZERO,
        limit => Duration::from_secs(1) / limit,
    };

    let mut renderer = Renderer::new(size.width, size.height, size.cell_aspect);
    let mut frame = Frame::new(size.width, size.height);
    let mut shown = frame.clone();
    let mut encoder = Encoder::new();
    let mut angles = Angles::default();

    let mut start = Instant::now();
    let mut deadline = start;
    let mut last = Duration::ZERO;

    while !term::should_exit() && args.frames.is_none_or(|limit| stats.frames < limit) {
        if term::take_redraw() {
            *size = Size::query();
            renderer = Renderer::new(size.width, size.height, size.cell_aspect);
            frame = Frame::new(size.width, size.height);
            shown = frame.clone();
            encoder = Encoder::new();
            screen.reset()?;
        }

        angles.advance();
        renderer.render(&angles, &mut frame);
        if args.debug && stats.frames > 0 {
            let us = last.as_micros();
            frame.write_text(0, &format!("{:>8.2}fps", fps(last)));
            frame.write_text(1, &format!("{:>8.2}ms ({us:>7}us)", us as f64 / 1e3));
        }

        let output = encoder.encode(&shown, &frame);
        screen.write(output)?;
        stats.bytes += output.len() as u64;
        std::mem::swap(&mut shown, &mut frame);

        // Sleep towards a fixed schedule so that errors don't add up, but
        // start over instead of rushing to catch up after falling behind.
        let done = Instant::now();
        deadline = (deadline + period).max(done);
        if deadline > done {
            term::sleep(deadline - done);
        }

        let next_start = Instant::now();
        last = next_start - start;
        stats.frames += 1;
        stats.elapsed += last;
        stats.busy += done - start;
        start = next_start;
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args = Args::parse();
    term::handle_signals();

    let mut size = Size::query();
    let mut stats = Stats::default();
    let result = run(&args, &mut size, &mut stats);

    if args.debug && result.is_ok() {
        stats.print(size);
    }
    match result {
        // The reader of our output has left, which is no failure of ours.
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

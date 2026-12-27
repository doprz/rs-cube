// Copyright (c) 2023 doprz
// SPDX-License-Identifier: MIT OR Apache-2.0
use clap::Parser;
use libc::{ioctl, signal, winsize, SIGINT, STDOUT_FILENO, TIOCGWINSZ};
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use rs_cube::frame::{write_diff, Frame};
use rs_cube::render::{Angles, Renderer};
use rs_cube::{ansi_escape_code, color};

static SIGINT_CALLED: AtomicBool = AtomicBool::new(false);

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
pub struct Args {
    /// Enable debug info
    #[arg(short, long, default_value_t = false)]
    debug: bool,

    #[arg(short, long, default_value_t = 60u32)]
    fps_limit: u32,

    /// Exit after this many frames
    #[arg(short = 'n', long)]
    frames: Option<u64>,
}

/// Height of a cell divided by its width, if the terminal does not say.
const DEFAULT_CELL_ASPECT: f32 = 2.0;

/// Columns, rows and cell aspect ratio of the terminal.
fn get_term_size() -> Result<(u16, u16, f32), &'static str> {
    let mut size = winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };

    unsafe {
        ioctl(STDOUT_FILENO, TIOCGWINSZ, &mut size);
        if size.ws_col != 0 && size.ws_row != 0 {
            let cell_width = size.ws_xpixel as f32 / size.ws_col as f32;
            let cell_height = size.ws_ypixel as f32 / size.ws_row as f32;
            let cell_aspect = if cell_width > 0.0 && cell_height > 0.0 {
                (cell_height / cell_width).clamp(0.5, 4.0)
            } else {
                DEFAULT_CELL_ASPECT
            };
            Ok((size.ws_col, size.ws_row, cell_aspect))
        } else {
            Err("ioctl failed()")
        }
    }
}

fn handle_exit() {
    print!("{}", ansi_escape_code::EraseScreen);
    print!("{}", ansi_escape_code::DisableAltBuffer);
    print!("{}", color::RESET);
    print!("{}", ansi_escape_code::CursorVisible);
}

fn handle_sigint() {
    SIGINT_CALLED.store(true, Ordering::Relaxed);
}

fn main() {
    unsafe {
        signal(SIGINT, handle_sigint as *const () as usize);
    }

    let args = Args::parse();

    print!("{}", ansi_escape_code::EnableAltBuffer);
    print!("{}", ansi_escape_code::EraseScreen);
    print!("{}", ansi_escape_code::CursorInvisible);

    let mut width: u16 = 100;
    let mut height: u16 = 50;
    let mut cell_aspect = DEFAULT_CELL_ASPECT;

    let term_size = get_term_size();

    match term_size {
        Ok(s) => {
            width = s.0;
            height = s.1;
            cell_aspect = s.2;
        }
        Err(err) => {
            println!("{}", err)
        }
    }

    let area = width as usize * height as usize;
    let mut handle = io::BufWriter::with_capacity(area * 3, io::stdout().lock());

    let renderer = Renderer::new(width, height, cell_aspect);
    let mut frame = Frame::new(width, height);
    let mut frame_prev = Frame::new(width, height);
    let mut angles = Angles::default();

    let mut frame_times: Vec<u128> = Vec::new();
    let mut frame_count: u64 = 0;

    while !SIGINT_CALLED.load(Ordering::Relaxed) && args.frames != Some(frame_count) {
        let start = std::time::Instant::now();
        angles.advance();
        std::mem::swap(&mut frame, &mut frame_prev);
        renderer.render(&angles, &mut frame);
        write_diff(&mut handle, &frame_prev, &frame).unwrap();

        {
            let us_duration = start.elapsed().as_micros();
            let frame_duration_micro: u32 = 1_000_000
                / (if args.fps_limit != 0 {
                    args.fps_limit
                } else {
                    1
                });
            if args.fps_limit != 0 && us_duration < frame_duration_micro.into() {
                let diff = frame_duration_micro as u128 - us_duration;
                let sleep_dur = std::time::Duration::from_micros(diff.try_into().unwrap());
                std::thread::sleep(sleep_dur);
            }
        }

        if args.debug {
            let us_duration = start.elapsed().as_micros();
            let ms_duration = us_duration as f64 / 1000.0;
            let fps: f64 = 1_000_000.0 / (us_duration as f64);

            frame_times.push(us_duration);

            write!(
                handle,
                "{}{}{}\r",
                ansi_escape_code::SetCursorPos(1, 1 + 11),
                color::RESET,
                ansi_escape_code::EraseLineStartToCursor
            )
            .unwrap();
            write!(handle, "{fps:>8.2}fps", fps = fps).unwrap();

            write!(
                handle,
                "{}{}{}\r",
                ansi_escape_code::SetCursorPos(2, 1 + 22),
                color::RESET,
                ansi_escape_code::EraseLineStartToCursor
            )
            .unwrap();
            write!(
                handle,
                "{ms:>8.2}ms ({us:>7}us)",
                ms = ms_duration,
                us = us_duration
            )
            .unwrap();
        }

        handle.flush().expect("Error flushing handle");
        frame_count += 1;
    }

    handle_exit();

    if args.debug {
        println!("Width: {} | Height: {}", width, height);

        let sum: u128 = frame_times.iter().sum();
        let frames = frame_times.len();
        let frame_avg = if frames == 0 {
            sum
        } else {
            sum / frames as u128
        };
        let fps_avg = if frame_avg == 0 {
            0
        } else {
            1_000_000 / frame_avg
        };

        println!("Frame Average: {}us", frame_avg);
        println!("FPS Average: {}", fps_avg);
    }
}

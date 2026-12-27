//! Terminal state, signals and sleeping.
use crate::ansi;
use std::io::{self, Write};
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use std::{panic, ptr};

/// Used if the terminal does not report its size.
const DEFAULT_SIZE: Size = Size {
    width: 100,
    height: 50,
    cell_aspect: 2.0,
};

static EXIT: AtomicBool = AtomicBool::new(false);
static REDRAW: AtomicBool = AtomicBool::new(false);

/// Input settings to return to on exit, if stdin is a terminal.
static ORIGINAL_INPUT: OnceLock<Option<libc::termios>> = OnceLock::new();
/// Whether there is anything for `restore` to undo.
static ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: u16,
    pub height: u16,
    /// Height of a cell divided by its width.
    pub cell_aspect: f32,
}

impl Size {
    /// Size of the terminal on stdout.
    pub fn query() -> Self {
        let mut size = MaybeUninit::<libc::winsize>::zeroed();
        // SAFETY: TIOCGWINSZ writes a `winsize`, for which zero is valid.
        let size = unsafe {
            libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, size.as_mut_ptr());
            size.assume_init()
        };
        if size.ws_col == 0 || size.ws_row == 0 {
            return DEFAULT_SIZE;
        }

        let cell_width = size.ws_xpixel as f32 / size.ws_col as f32;
        let cell_height = size.ws_ypixel as f32 / size.ws_row as f32;
        Self {
            width: size.ws_col,
            height: size.ws_row,
            cell_aspect: if cell_width > 0.0 && cell_height > 0.0 {
                (cell_height / cell_width).clamp(0.5, 4.0)
            } else {
                DEFAULT_SIZE.cell_aspect
            },
        }
    }
}

/// The terminal in full-screen mode. Dropping it restores the terminal, as
/// does a panic.
#[derive(Debug)]
pub struct Screen(());

impl Screen {
    pub fn enter() -> io::Result<Self> {
        ORIGINAL_INPUT.get_or_init(|| {
            let mut input = MaybeUninit::uninit();
            // SAFETY: on success, tcgetattr has initialized `input`.
            unsafe {
                (libc::tcgetattr(libc::STDIN_FILENO, input.as_mut_ptr()) == 0)
                    .then(|| input.assume_init())
            }
        });

        let default_hook = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            restore();
            default_hook(info);
        }));

        let screen = Self(());
        screen.reset()?;
        Ok(screen)
    }

    /// Set up the terminal again and clear it.
    pub fn reset(&self) -> io::Result<()> {
        ACTIVE.store(true, Ordering::Relaxed);
        if let Some(Some(original)) = ORIGINAL_INPUT.get() {
            // Typed characters would be echoed on top of the cube.
            let mut input = *original;
            input.c_lflag &= !(libc::ECHO | libc::ICANON);
            // SAFETY: `input` is a valid `termios`.
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &input) };
        }
        self.write(
            [
                ansi::ENABLE_ALT_BUFFER,
                ansi::RESET_COLOR,
                ansi::ERASE_SCREEN,
                ansi::CURSOR_INVISIBLE,
            ]
            .concat()
            .as_bytes(),
        )
    }

    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        stdout.write_all(bytes)?;
        stdout.flush()
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        restore();
    }
}

fn restore() {
    if !ACTIVE.swap(false, Ordering::Relaxed) {
        return;
    }
    let output = [
        ansi::END_SYNC,
        ansi::RESET_COLOR,
        ansi::ERASE_SCREEN,
        ansi::DISABLE_ALT_BUFFER,
        ansi::CURSOR_VISIBLE,
    ]
    .concat();
    // SAFETY: the pointers are valid for the duration of each call. This
    // bypasses `io::stdout` because a panic may have interrupted its use.
    unsafe {
        libc::write(libc::STDOUT_FILENO, output.as_ptr().cast(), output.len());
        if let Some(Some(original)) = ORIGINAL_INPUT.get() {
            // Also discards what was typed, so that the shell won't run it.
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, original);
        }
    }
}

extern "C" fn on_signal(signal: libc::c_int) {
    match signal {
        libc::SIGWINCH | libc::SIGCONT => REDRAW.store(true, Ordering::Relaxed),
        _ => EXIT.store(true, Ordering::Relaxed),
    }
}

pub fn handle_signals() {
    for signal in [
        libc::SIGINT,
        libc::SIGTERM,
        libc::SIGHUP,
        libc::SIGQUIT,
        libc::SIGWINCH,
        libc::SIGCONT,
    ] {
        // SAFETY: zero is a valid `sigaction`, and the handler only stores to
        // atomics. Without SA_RESTART, signals interrupt `sleep`.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
            libc::sigaction(signal, &action, ptr::null_mut());
        }
    }
}

/// Whether a signal has asked the program to end.
pub fn should_exit() -> bool {
    EXIT.load(Ordering::Relaxed)
}

/// Whether the terminal was resized, or the program resumed, since last asked.
pub fn take_redraw() -> bool {
    REDRAW.swap(false, Ordering::Relaxed)
}

/// Sleep until the time has passed or a signal arrives.
pub fn sleep(duration: Duration) {
    let time = libc::timespec {
        tv_sec: duration.as_secs() as libc::time_t,
        tv_nsec: duration.subsec_nanos() as _,
    };
    // SAFETY: `time` is valid, and the remaining time may be null.
    unsafe { libc::nanosleep(&time, ptr::null_mut()) };
}

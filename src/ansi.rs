//! Terminal escape sequences.
pub const CURSOR_VISIBLE: &str = "\x1B[?25h";
pub const CURSOR_INVISIBLE: &str = "\x1B[?25l";
pub const ERASE_SCREEN: &str = "\x1B[2J";
pub const ENABLE_ALT_BUFFER: &str = "\x1B[?1049h";
pub const DISABLE_ALT_BUFFER: &str = "\x1B[?1049l";
pub const RESET_COLOR: &str = "\x1B[0m";

/// Hold back drawing until `END_SYNC`, so that no partial frame is shown.
/// Terminals without support ignore both.
pub const BEGIN_SYNC: &str = "\x1B[?2026h";
pub const END_SYNC: &str = "\x1B[?2026l";

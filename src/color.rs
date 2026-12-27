/// Foreground colors. Values are SGR codes, all of which have two digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 30,
    Red = 31,
    Green = 32,
    Yellow = 33,
    Blue = 34,
    White = 37,
    Default = 39,
    BrightRed = 91,
}

//! The TWB board text format. See `docs/SPEC.md` §3.
//!
//! The bar for this crate is a lossless round trip: for every board in
//! the suite, `write(read(write(b)))` equals `write(b)` byte for byte, and
//! `read(write(b))` equals `b` field for field.

use tw_core::board::Board;
use tw_core::NotImplemented;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

#[derive(Debug)]
pub enum Error {
    Format(FormatError),
    NotImplemented(NotImplemented),
}

impl From<NotImplemented> for Error {
    fn from(e: NotImplemented) -> Self {
        Error::NotImplemented(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Format(e) => write!(f, "{}:{}: {}", e.line, e.col, e.message),
            Error::NotImplemented(e) => write!(f, "{e}"),
        }
    }
}

pub mod lex;

/// Parse a TWB document.
pub fn read(src: &str) -> Result<Board, Error> {
    let _tokens = lex::tokens(src).map_err(Error::Format)?;
    Err(NotImplemented::new("TW-201", "TWB reader").into())
}

/// Write a board as a canonical TWB document.
pub fn write(_board: &Board) -> Result<String, Error> {
    Err(NotImplemented::new("TW-202", "TWB writer").into())
}

//! Decode errors.
//!
//! Messages never include the file path: errors can reach logs, and paths are
//! identifying (CLAUDE.md §6 rule 3).

use thiserror::Error;

/// Why a decode failed.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum RawError {
    /// The file is not a RAW format we support.
    #[error("unsupported RAW format: {0}")]
    Unsupported(String),
    /// The file is truncated, corrupt or fails an internal consistency check.
    #[error("corrupt or truncated RAW data: {0}")]
    Corrupt(String),
    /// The decoder ran out of memory or the image exceeds our limits.
    #[error("image is too large to decode: {0}")]
    TooLarge(String),
    /// The decoder produced no image data.
    #[error("decoder returned no image data")]
    Empty,
    /// The C shim reported a format we do not expect (a build/ABI mismatch).
    #[error("decoder returned an unexpected image format: {0}")]
    UnexpectedFormat(String),
    /// The file could not be read.
    #[error("cannot read the input file: {0}")]
    Io(String),
}

impl RawError {
    /// Map a LibRaw error code to our error type (libraw_const.h,
    /// `enum LibRaw_errors`).
    pub(crate) fn from_libraw(code: i32, message: &str) -> Self {
        match code {
            // LIBRAW_FILE_UNSUPPORTED
            -2 => RawError::Unsupported(message.to_owned()),
            // LIBRAW_DATA_ERROR, LIBRAW_IO_ERROR, LIBRAW_BAD_CROP
            -100008 | -100009 | -100011 => RawError::Corrupt(message.to_owned()),
            // LIBRAW_UNSUFFICIENT_MEMORY, LIBRAW_TOO_BIG, LIBRAW_MEMPOOL_OVERFLOW
            -100007 | -100012 | -100013 => RawError::TooLarge(message.to_owned()),
            // LIBRAW_NOT_IMPLEMENTED
            -8 => RawError::Unsupported(message.to_owned()),
            _ => RawError::Corrupt(message.to_owned()),
        }
    }
}

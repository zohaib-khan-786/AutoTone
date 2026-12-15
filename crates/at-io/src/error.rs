//! I/O errors. Messages never contain file paths (CLAUDE.md §6 rule 3).

use thiserror::Error;

/// Why an image or sidecar operation failed.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum IoError {
    /// The container or pixel stream is malformed.
    #[error("corrupt image data: {0}")]
    Corrupt(String),
    /// The format is not supported by this build.
    #[error("unsupported image format: {0}")]
    Unsupported(String),
    /// The file could not be read or written.
    #[error("I/O error: {0}")]
    Io(String),
    /// The sidecar is invalid.
    #[error("invalid sidecar: {0}")]
    Sidecar(String),
}

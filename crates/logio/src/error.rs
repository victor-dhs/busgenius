//! Errors of the native log format.

use std::path::PathBuf;

/// Error raised while reading or writing a native log file.
#[derive(Debug, thiserror::Error)]
pub enum LogError {
    /// Underlying I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// The file does not start with the native log magic.
    #[error("not a Busgenius log file (bad magic)")]
    BadMagic,
    /// The file version is not supported by this build.
    #[error("unsupported log format version {0}")]
    UnsupportedVersion(u16),
    /// The file content is inconsistent.
    #[error("corrupt log at byte {offset}: {reason}")]
    Corrupt {
        /// Byte offset of the problem in the file.
        offset: u64,
        /// What is wrong.
        reason: &'static str,
    },
    /// The target file already exists and is never overwritten.
    #[error("file already exists: {}", .0.display())]
    AlreadyExists(PathBuf),
}

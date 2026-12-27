//! The `.satch` file.
//!
//! ```text
//! 8 bytes   "SATCHEL" and the format number (1)
//! 32 bytes  the developer's public key (Ed25519)
//! 64 bytes  signature over "satchel-1\0" + header
//! 4 bytes   header length, little endian
//! header    JSON: the manifest and the list of files (path, size, SHA-256, may it run)
//! the rest  one zstd stream: the files' contents, one after another, in that order
//! ```
//!
//! There are no links, owners, devices or install scripts in the format, so
//! unpacking one can only ever make plain files inside the folder it was given.
mod manifest;
mod package;

pub use manifest::{check_id, is_own, OWN, Action, Internet, Manifest, Permissions, Reason, Shortcut, CATEGORIES, RESERVED};
pub use package::{fingerprint, load_or_create_key, pack, Entry, Header, Input, Opened};

/// What went wrong, and what to do about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub message: String,
    pub fix: String,
}

impl Problem {
    pub fn new(message: impl Into<String>, fix: impl Into<String>) -> Self {
        Self { message: message.into(), fix: fix.into() }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        if !self.fix.is_empty() {
            write!(f, "\n  How to fix it: {}", self.fix)?;
        }
        Ok(())
    }
}

impl std::error::Error for Problem {}

pub type Result<T> = std::result::Result<T, Problem>;

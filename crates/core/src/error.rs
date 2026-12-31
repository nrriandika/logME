use std::{fmt, io, path::PathBuf};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// The vault folder is missing, for example on an unplugged drive.
    VaultMissing(PathBuf),
    /// The file exists but is not UTF-8. It is left alone.
    NotUtf8(PathBuf),
    /// Another program kept changing or locking the file.
    Busy(PathBuf),
    /// The content on disk no longer matches what the user was looking at.
    Conflict(String),
    Invalid(String),
    Io(PathBuf, io::Error),
}

impl Error {
    /// Stable identifier the UI can branch on.
    pub fn code(&self) -> &'static str {
        match self {
            Error::VaultMissing(_) => "vault-missing",
            Error::NotUtf8(_) => "not-utf8",
            Error::Busy(_) => "busy",
            Error::Conflict(_) => "conflict",
            Error::Invalid(_) => "invalid",
            Error::Io(..) => "io",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::VaultMissing(p) => write!(f, "The vault folder is not available: {}", p.display()),
            Error::NotUtf8(p) => write!(f, "{} is not UTF-8 text, so it was not changed.", p.display()),
            Error::Busy(p) => write!(f, "{} is in use by another program. Try again.", p.display()),
            Error::Conflict(m) | Error::Invalid(m) => f.write_str(m),
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
        }
    }
}

impl std::error::Error for Error {}

//! One error for the whole app: the sign-in's, Files', the state database's. `message` is the
//! server's own sentence when it sent one (OwnWing and Files word their errors in the person's
//! language), so it is shown as it is; `describe` is the sentence for the person.
use std::fmt;

use crate::words::{t, tf};

#[derive(Debug)]
pub enum Error {
    /// No refresh token, or OwnWing refused it (`invalid_grant`): sign in again.
    SignedOut,
    /// The server answered with an error status; `message` is its `{error}` or `error_description`.
    Http { status: u16, message: String },
    /// The server couldn't be reached (offline, DNS, TLS): the reason, in English.
    Network(String),
    /// The browser sign-in went wrong (or was refused): a sentence for the person.
    SignIn(String),
    /// An answer we don't understand.
    Protocol(String),
    /// This account has no Files.
    NoFiles,
    /// The address isn't an OwnWing.
    NotOwnWing,
    /// The secret store said no.
    Store(String),
    Io(std::io::Error),
    Db(rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Http { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// A sentence for the person.
    pub fn describe(&self) -> String {
        match self {
            Error::Network(e) => tf("drive.error.network", "Can't reach OwnWing: {error}", &[("error", e)]),
            Error::Http { message, .. } => message.clone(),
            Error::SignedOut => t("drive.status.signedout", "Not signed in"),
            Error::SignIn(m) => m.clone(),
            Error::NoFiles => t("drive.error.nofiles", "Files isn't on for your account."),
            Error::NotOwnWing => t("drive.error.notownwing", "That address isn't an OwnWing."),
            Error::Store(e) => tf("drive.error.store", "Can't keep your sign-in on this PC: {error}", &[("error", e)]),
            Error::Protocol(m) => m.clone(),
            Error::Io(e) => e.to_string(),
            Error::Db(e) => e.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::SignedOut => write!(f, "signed out"),
            Error::Http { status, message } => write!(f, "{status}: {message}"),
            Error::NoFiles => write!(f, "no Files"),
            Error::NotOwnWing => write!(f, "not an OwnWing"),
            Error::Network(m) | Error::SignIn(m) | Error::Protocol(m) | Error::Store(m) => write!(f, "{m}"),
            Error::Io(e) => write!(f, "{e}"),
            Error::Db(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Protocol(e.to_string())
    }
}

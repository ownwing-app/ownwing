//! The engine's errors. `message` is the server's own sentence when it sent one (Files and OwnWing ID
//! word their errors in the person's language), so the apps can show it as it is.
use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// No refresh token, or OwnWing ID refused it (`invalid_grant`): sign in again.
    SignedOut,
    /// The server answered with an error status; `message` is its `{error}` or `error_description`.
    Http { status: u16, message: String },
    /// The server couldn't be reached (offline, DNS, TLS).
    Network(String),
    /// The sign-in callback was refused (wrong state, an `error=` from OwnWing ID, no code).
    SignIn(String),
    /// An answer we don't understand.
    Protocol(String),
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

    /// A short code for the apps (`ffi`): what to show, and whether to ask for a sign-in.
    pub fn code(&self) -> &'static str {
        match self {
            Error::SignedOut => "signed_out",
            Error::Http { status: 403, .. } => "forbidden",
            Error::Http { status: 404, .. } => "not_found",
            Error::Http { status: 409, .. } => "conflict",
            Error::Http { status: 507, .. } => "full",
            Error::Http { .. } => "http",
            Error::Network(_) => "offline",
            Error::SignIn(_) => "signin",
            Error::Protocol(_) => "protocol",
            Error::Io(_) => "io",
            Error::Db(_) => "db",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::SignedOut => write!(f, "signed out"),
            Error::Http { status, message } => write!(f, "{status}: {message}"),
            Error::Network(m) | Error::SignIn(m) | Error::Protocol(m) => write!(f, "{m}"),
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

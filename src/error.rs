//! The error type every command returns, and the exit code each kind maps to.
//!
//! Exit codes: 0 success; 1 target/config problem or declined at a prompt; 2 usage error
//! (unknown `-m` name, invalid branch name, no terminal without `--yes`, ...); 3 at least one
//! repository failed. Clap's own usage errors exit 2 before any of this runs.

use std::fmt;

/// Result alias used throughout jef.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error that ends the command with a specific exit code.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Wrong use of the command line (exit 2), printed to stderr as `error: <message>`.
    #[error("{0}")]
    Usage(String),
    /// Target directory or configuration problem (exit 1), printed to stderr.
    #[error("{0}")]
    Config(String),
    /// The user answered no at a prompt (exit 1), printed to stdout.
    #[error("{0}")]
    Declined(String),
    /// A prompt was needed but stdin is not a terminal (exit 2), printed to stdout.
    #[error("{0}")]
    NoTerminal(String),
    /// At least one repository failed (exit 3). Nothing more is printed: the summary said it.
    #[error("{0} repositories failed")]
    RepoFailures(usize),
    /// Anything else, e.g. git could not be started (exit 1), printed to stderr.
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl Error {
    /// The process exit code for this error.
    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Usage(_) | Error::NoTerminal(_) => 2,
            Error::Config(_) | Error::Declined(_) | Error::Other(_) => 1,
            Error::RepoFailures(_) => 3,
        }
    }

    /// Shorthand for a usage error.
    pub fn usage(message: impl fmt::Display) -> Self {
        Error::Usage(message.to_string())
    }

    /// Shorthand for a configuration error.
    pub fn config(message: impl fmt::Display) -> Self {
        Error::Config(message.to_string())
    }

    /// Print the error where it belongs (see the variants).
    pub fn report(&self) {
        match self {
            Error::RepoFailures(_) => {}
            Error::Declined(m) | Error::NoTerminal(m) => println!("{m}"),
            Error::Usage(m) => eprintln!("error: {m}"),
            Error::Config(m) => eprintln!("{m}"),
            Error::Other(e) => eprintln!("error: {e:#}"),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Other(e.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes() {
        assert_eq!(Error::usage("x").exit_code(), 2);
        assert_eq!(Error::config("x").exit_code(), 1);
        assert_eq!(Error::Declined("x".into()).exit_code(), 1);
        assert_eq!(Error::NoTerminal("x".into()).exit_code(), 2);
        assert_eq!(Error::RepoFailures(1).exit_code(), 3);
        assert_eq!(Error::Other(anyhow::anyhow!("x")).exit_code(), 1);
    }
}

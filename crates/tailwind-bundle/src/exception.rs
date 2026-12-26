//! The exceptions the bundle throws or lets through: one error type,
//! its PHP class a [`Class`].
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard};
use std::{error, fmt, result};

/// The PHP class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `\RuntimeException`.
    Runtime,
    /// `\InvalidArgumentException`.
    InvalidArgument,
    /// `\LogicException`.
    Logic,
    /// `\TypeError`.
    TypeError,
    /// `\Error`.
    Error,
    /// `\Exception`: an unknown platform or architecture.
    Exception,
    /// An exception of symfony/http-client or its contracts (the binary
    /// download); its message is kept, its class is not.
    HttpClient,
    /// An exception of symfony/process; its message is kept, its class
    /// is not.
    Process,
    /// An exception of symfony/yaml (the bundle's configuration file); its
    /// message is kept, its class is not.
    Yaml,
    /// A PHP warning of a file function (`mkdir()`, `fopen()`,
    /// `fwrite()`, `file_get_contents()`), which PHP reports and goes on
    /// from; here the call fails.
    Warning,
}

impl Class {
    /// The PHP class name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Runtime => "RuntimeException",
            Self::InvalidArgument => "InvalidArgumentException",
            Self::Logic => "LogicException",
            Self::TypeError => "TypeError",
            Self::Error => "Error",
            Self::Exception => "Exception",
            Self::HttpClient => "Symfony\\Contracts\\HttpClient\\Exception\\ExceptionInterface",
            Self::Process => "Symfony\\Component\\Process\\Exception\\ExceptionInterface",
            Self::Yaml => "Symfony\\Component\\Yaml\\Exception\\ExceptionInterface",
            Self::Warning => "ErrorException",
        }
    }
}

/// A thrown exception.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Its class.
    pub class: Class,
    /// `getMessage()`.
    pub message: String,
}

impl Error {
    /// `new $class($message)`.
    #[must_use]
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
        }
    }

    /// `new \RuntimeException($message)`.
    #[must_use]
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(Class::Runtime, message)
    }

    /// `new \InvalidArgumentException($message)`.
    #[must_use]
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl error::Error for Error {}

impl From<symfony_http_client::Exception> for Error {
    fn from(error: symfony_http_client::Exception) -> Self {
        Self::new(
            Class::HttpClient,
            String::from_utf8_lossy(error.message().as_bytes()).into_owned(),
        )
    }
}

impl From<php2rs_rustfony_process::Error> for Error {
    fn from(error: php2rs_rustfony_process::Error) -> Self {
        Self::new(Class::Process, error.message())
    }
}

/// A lock, or a `RuntimeException` when a thread panicked while it held
/// it.
///
/// # Errors
///
/// When the lock is poisoned.
pub fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| Error::runtime("A thread panicked while it held a lock."))
}

/// A `Result` of [`Error`].
pub type Result<T> = result::Result<T, Error>;

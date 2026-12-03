use std::fmt;
use std::io;

#[derive(Debug)]
pub enum ConfigErrorKind {
    InvalidFormat(String),
}

impl fmt::Display for ConfigErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigErrorKind::InvalidFormat(msg) => write!(f, "{}", msg),
        }
    }
}

#[derive(Debug)]
pub enum RlsError {
    Io(io::Error),
    Config(ConfigErrorKind),
}

impl fmt::Display for RlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RlsError::Io(err) => write!(f, "{}", err),
            RlsError::Config(kind) => write!(f, "{}", kind),
        }
    }
}

impl std::error::Error for RlsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RlsError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for RlsError {
    fn from(err: io::Error) -> Self {
        RlsError::Io(err)
    }
}

pub type Result<T, E = RlsError> = std::result::Result<T, E>;

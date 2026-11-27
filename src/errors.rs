use std::{fmt, io};

#[derive(Debug)]
pub(crate) enum RaminfoError {
    Io(io::Error),
    InvalidInput(String),
    NotFound(String),
    InvalidData(String),
    PermissionDenied(String),
}

impl fmt::Display for RaminfoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RaminfoError::Io(e) => write!(f, "Error de E/S: {e}"),
            RaminfoError::InvalidInput(msg) => write!(f, "Entrada inválida: {msg}"),
            RaminfoError::NotFound(msg) => write!(f, "No encontrado: {msg}"),
            RaminfoError::InvalidData(msg) => write!(f, "Datos inválidos: {msg}"),
            RaminfoError::PermissionDenied(msg) => write!(f, "Permisos insuficientes: {msg}"),
        }
    }
}

impl std::error::Error for RaminfoError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RaminfoError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for RaminfoError {
    fn from(err: io::Error) -> Self {
        match err.kind() {
            io::ErrorKind::PermissionDenied => RaminfoError::PermissionDenied(err.to_string()),
            io::ErrorKind::NotFound => RaminfoError::NotFound(err.to_string()),
            io::ErrorKind::InvalidData => RaminfoError::InvalidData(err.to_string()),
            io::ErrorKind::InvalidInput => RaminfoError::InvalidInput(err.to_string()),
            _ => RaminfoError::Io(err),
        }
    }
}

pub(crate) type Result<T> = std::result::Result<T, RaminfoError>;
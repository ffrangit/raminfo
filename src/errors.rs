use std::{borrow::Cow, fmt, io};

/// Escape non-printable characters while keeping slot names copyable.
pub fn escape_terminal_text(value: &str) -> Cow<'_, str> {
    let mut escaped = String::new();
    let mut start = 0;
    for (index, ch) in value.char_indices() {
        if matches!(ch, '\'' | '"' | '\\') || ch.escape_debug().count() == 1 {
            continue;
        }
        escaped.push_str(&value[start..index]);
        escaped.extend(ch.escape_debug());
        start = index + ch.len_utf8();
    }
    if start == 0 {
        return Cow::Borrowed(value);
    }
    escaped.push_str(&value[start..]);
    Cow::Owned(escaped)
}

#[derive(Debug)]
pub enum RaminfoError {
    Io {
        context: Option<String>,
        source: io::Error,
    },
    InvalidInput(String),
    NotFound(String),
    InvalidData(String),
    /// Kept for compatibility. Filesystem errors use [Self::Io] with the original error kind.
    PermissionDenied(String),
}

fn io_error_category(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "Permisos insuficientes",
        io::ErrorKind::NotFound => "No encontrado",
        io::ErrorKind::InvalidData => "Datos inválidos",
        io::ErrorKind::InvalidInput => "Entrada inválida",
        _ => "Error de E/S",
    }
}

impl fmt::Display for RaminfoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RaminfoError::Io { context, source } => {
                let category = io_error_category(source);
                match context {
                    Some(context) => write!(f, "{category}: {context}: {source}"),
                    None => write!(f, "{category}: {source}"),
                }
            }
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
            RaminfoError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<io::Error> for RaminfoError {
    fn from(source: io::Error) -> Self {
        RaminfoError::Io {
            context: None,
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, RaminfoError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_conversion_preserves_source_and_error_kind() {
        let error = RaminfoError::from(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "acceso denegado",
        ));

        let RaminfoError::Io { context, source } = &error else {
            panic!("expected I/O error");
        };
        assert!(context.is_none());
        assert_eq!(source.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            std::error::Error::source(&error)
                .expect("missing source")
                .to_string(),
            "acceso denegado"
        );
        assert!(error.to_string().contains("Permisos insuficientes"));
    }
}

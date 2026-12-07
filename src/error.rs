use std::{
    backtrace::{Backtrace, BacktraceStatus},
    error::Error,
    fmt,
};

/// Maximum number of characters of context (e.g. received XML) kept in an error.
const MAX_CONTEXT_CHARS: usize = 2000;

/// The phase of the client in which an error occurred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// Connecting to the game server failed.
    Connect,
    /// Joining a game failed.
    Join,
    /// Sending data to the server failed.
    Send,
    /// Reading data from the server failed.
    Receive,
    /// The server closed the connection.
    ConnectionClosed,
    /// A message from the server could not be parsed.
    Parse,
    /// The server sent a message the client did not expect.
    Protocol,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ErrorKind::Connect => "Could not connect to the game server",
            ErrorKind::Join => "Could not join the game",
            ErrorKind::Send => "Could not send data to the game server",
            ErrorKind::Receive => "Could not receive data from the game server",
            ErrorKind::ConnectionClosed => "The game server closed the connection",
            ErrorKind::Parse => "Could not parse a message from the game server",
            ErrorKind::Protocol => "Received an unexpected message from the game server",
        })
    }
}

/// An error of the client, e.g. a lost connection or a message that could not be parsed.
///
/// `Display` (`{}`) gives a short description with its cause.
/// `Debug` (`{:?}`) gives the full report: description, cause and context
/// (e.g. the received XML). Returning the error from `main` or calling `unwrap`
/// prints the full report.
///
/// The backtrace of where the error was created is only captured if the
/// environment variable `RUST_BACKTRACE=1` (or `RUST_LIB_BACKTRACE=1`) is set.
/// Otherwise the report contains a hint how to enable it.
pub struct ClientError {
    kind: ErrorKind,
    message: String,
    context: Option<String>,
    source: Option<Box<dyn Error + Send + Sync>>,
    backtrace: Backtrace,
}

impl ClientError {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            context: None,
            source: None,
            // Only captured if RUST_BACKTRACE or RUST_LIB_BACKTRACE is set.
            backtrace: Backtrace::capture(),
        }
    }

    /// Adds context, e.g. the XML that was received. Long context is shortened.
    pub(crate) fn with_context(mut self, context: impl Into<String>) -> Self {
        let context: String = context.into();
        self.context = Some(if context.chars().count() > MAX_CONTEXT_CHARS {
            let shortened: String = context.chars().take(MAX_CONTEXT_CHARS).collect();
            format!("{} ... (shortened)", shortened)
        } else {
            context
        });
        self
    }

    /// Adds the underlying error.
    pub(crate) fn with_source(mut self, source: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// The phase in which the error occurred.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// The description of what went wrong.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Additional information, e.g. the XML that was received.
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    /// The backtrace of where the error was created.
    /// Only captured if `RUST_BACKTRACE=1` is set, see [`Backtrace::capture`].
    pub fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)?;
        if let Some(source) = &self.source {
            write!(f, " (caused by: {})", source)?;
        }
        Ok(())
    }
}

impl fmt::Debug for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.kind)?;
        writeln!(f, "  message: {}", self.message)?;
        if let Some(source) = &self.source {
            writeln!(f, "  caused by: {}", source)?;
        }
        if let Some(context) = &self.context {
            writeln!(f, "  context:")?;
            for line in context.lines() {
                writeln!(f, "    {}", line)?;
            }
        }
        if self.backtrace.status() == BacktraceStatus::Captured {
            writeln!(f, "  backtrace:")?;
            write!(f, "{}", self.backtrace)?;
        } else {
            writeln!(f, "  backtrace: run with the environment variable RUST_BACKTRACE=1 to show where the error occurred")?;
        }
        Ok(())
    }
}

impl Error for ClientError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|source| source as &(dyn Error + 'static))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_contains_kind_message_and_cause() {
        let error = ClientError::new(ErrorKind::Parse, "could not find data class")
            .with_source("broken xml");

        assert_eq!(
            error.to_string(),
            "Could not parse a message from the game server: could not find data class (caused by: broken xml)"
        );
    }

    #[test]
    fn debug_contains_context_and_backtrace() {
        let error = ClientError::new(ErrorKind::Protocol, "unknown data class")
            .with_context("<room><data class=\"unknown\"/></room>");

        let report = format!("{:?}", error);

        assert!(report.contains("message: unknown data class"));
        assert!(report.contains("<room><data class=\"unknown\"/></room>"));
        assert!(report.contains("backtrace:"));
    }

    #[test]
    fn long_context_is_shortened() {
        let error = ClientError::new(ErrorKind::Parse, "too long")
            .with_context("x".repeat(MAX_CONTEXT_CHARS + 10));

        let context = error.context().expect("context should be set");

        assert!(context.ends_with("... (shortened)"));
        assert_eq!(context.chars().filter(|c| *c == 'x').count(), MAX_CONTEXT_CHARS);
    }
}

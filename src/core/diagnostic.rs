//! Compile-time errors as a host receives them: a short message, an optional
//! detail, a position (source id, line, column) and, when the lexer knows the
//! length of the token, a span. See `docs/errors.md`.

use std::fmt;

use crate::core::error::*;
use crate::core::position::*;

/// Which compilation stage found a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireDiagnosticKind {
    /// The lexer: an invalid number literal, `^`, `~`...
    Lexical,
    /// The parser: a missing `;`, an unexpected token...
    Syntax,
    /// The optimizer or the generator: assigning to a const, an unknown
    /// assignment target...
    Semantic,
}

/// A range of one source line: columns `start_column..end_column`, counted
/// from 1, end exclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FireSpan {
    pub source_id: usize,
    pub line: usize,
    pub start_column: usize,
    pub end_column: usize,
}

/// One compile-time error, ready to be rendered by a host.
#[derive(Debug, Clone)]
pub struct FireDiagnostic {
    pub kind: FireDiagnosticKind,
    /// What is wrong, short: `missing ';' after expression statement`.
    pub message: String,
    /// What was expected and what was found, or how to fix it:
    /// `expected ';', found '}'`.
    pub detail: Option<String>,
    /// Where: every lexical and syntax diagnostic has a position; a semantic
    /// one may not.
    pub position: Option<FirePosition>,
}

impl FireDiagnostic {
    pub fn new(
        kind: FireDiagnosticKind,
        message: impl Into<String>,
        detail: Option<String>,
        position: Option<FirePosition>,
    ) -> Self {
        Self {
            kind,
            message: message.into(),
            detail,
            position,
        }
    }

    /// The `position_id` the host passed when loading the source.
    pub fn source_id(&self) -> Option<usize> {
        self.position.as_ref().map(|position| position.id)
    }

    /// The line, counted from 1.
    pub fn line(&self) -> Option<usize> {
        self.position.as_ref().map(|position| position.line)
    }

    /// The column, counted from 1, a tab counting as 1 character (`None` when
    /// the position was not built from a token).
    pub fn column(&self) -> Option<usize> {
        self.position.as_ref().and_then(|position| position.column)
    }

    /// The source range of the token the diagnostic points at, when its
    /// column and length are known.
    pub fn span(&self) -> Option<FireSpan> {
        let position = self.position.as_ref()?;
        let start_column = position.column?;
        let length = position.length?;

        Some(FireSpan {
            source_id: position.id,
            line: position.line,
            start_column,
            end_column: start_column + length,
        })
    }

    /// `message: detail`, without the position.
    pub fn text(&self) -> String {
        match &self.detail {
            Some(detail) => format!("{}: {}", self.message, detail),
            None => self.message.clone(),
        }
    }

    /// `source_name:line:column: message: detail`, the usual compiler format,
    /// with `source_name` naming the source this diagnostic's `source_id`
    /// stands for.
    pub fn render(&self, source_name: &str) -> String {
        match self.location() {
            Some(location) => format!("{}:{}: {}", source_name, location, self.text()),
            None => format!("{}: {}", source_name, self.text()),
        }
    }

    fn location(&self) -> Option<String> {
        let position = self.position.as_ref()?;

        Some(match position.column {
            Some(column) => format!("{}:{}", position.line, column),
            None => format!("{}", position.line),
        })
    }

    pub fn same_as(&self, rhs: &Self) -> bool {
        let same_position = match (&self.position, &rhs.position) {
            (Some(left), Some(right)) => left.equals(right),
            (None, None) => true,
            _ => false,
        };

        self.kind == rhs.kind
            && self.message == rhs.message
            && self.detail == rhs.detail
            && same_position
    }

    /// Turns an error raised inside the compiler into diagnostics: positions
    /// are attached to their messages, errors that only name a category
    /// (`CannotMutateImmutable`) are dropped when a message explains them,
    /// and repeated diagnostics are kept once. Diagnostics created without a
    /// kind get `kind`.
    pub fn collect(kind: FireDiagnosticKind, error: FireError) -> Vec<FireDiagnostic> {
        let mut parts = Vec::new();
        flatten(kind, error, None, &mut parts);

        let has_messages = parts.iter().any(|part| matches!(part, Part::Message(_)));
        let first_position = parts.iter().find_map(|part| match part {
            Part::Position(position) => Some(position.clone()),
            Part::Message(diagnostic) | Part::Category(diagnostic) => diagnostic.position.clone(),
        });

        let mut diagnostics: Vec<FireDiagnostic> = Vec::new();

        for part in parts {
            let mut diagnostic = match part {
                Part::Message(diagnostic) => diagnostic,
                Part::Category(diagnostic) if !has_messages => diagnostic,
                Part::Category(_) | Part::Position(_) => continue,
            };

            if diagnostic.position.is_none() {
                diagnostic.position = first_position.clone();
            }

            if !diagnostics.iter().any(|seen| seen.same_as(&diagnostic)) {
                diagnostics.push(diagnostic);
            }
        }

        diagnostics
    }

    /// Like `collect`, as a single error: `FireError::Diagnostic` for one
    /// diagnostic, `FireError::Diagnostics` for several.
    pub fn into_error(kind: FireDiagnosticKind, error: FireError) -> FireError {
        let mut diagnostics = Self::collect(kind, error);

        if diagnostics.len() == 1 {
            return FireError::Diagnostic(diagnostics.remove(0));
        }

        if diagnostics.is_empty() {
            return FireError::Diagnostic(FireDiagnostic::new(
                kind,
                "compilation failed",
                None,
                None,
            ));
        }

        FireError::Diagnostics(diagnostics)
    }
}

impl fmt::Display for FireDiagnostic {
    /// `line:column: message: detail`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.location() {
            Some(location) => write!(f, "{}: {}", location, self.text()),
            None => write!(f, "{}", self.text()),
        }
    }
}

enum Part {
    /// A diagnostic with a message written for the user.
    Message(FireDiagnostic),
    /// An error that only names its category, rendered with its Rust name.
    Category(FireDiagnostic),
    Position(FirePosition),
}

fn flatten(
    kind: FireDiagnosticKind,
    error: FireError,
    position: Option<FirePosition>,
    parts: &mut Vec<Part>,
) {
    let message = match error {
        FireError::Stack(errors) => {
            for error in errors {
                flatten(kind, error, position.clone(), parts);
            }
            return;
        }

        FireError::Diagnostic(mut diagnostic) => {
            if diagnostic.position.is_none() {
                diagnostic.position = position;
            }
            parts.push(Part::Message(diagnostic));
            return;
        }

        FireError::Diagnostics(diagnostics) => {
            for diagnostic in diagnostics {
                flatten(
                    kind,
                    FireError::Diagnostic(diagnostic),
                    position.clone(),
                    parts,
                );
            }
            return;
        }

        FireError::PositionedMessage { message, position } => {
            parts.push(Part::Message(FireDiagnostic::new(
                kind,
                message,
                None,
                Some(position),
            )));
            return;
        }

        FireError::PositionedError { error, position } => {
            flatten(kind, *error, Some(position), parts);
            return;
        }

        FireError::Position(position) => {
            parts.push(Part::Position(position));
            return;
        }

        FireError::SyntaxError(message)
        | FireError::InternalError(message)
        | FireError::NotImplemented(message)
        | FireError::InvalidState(message)
        | FireError::DivisionByZero(message)
        | FireError::NoImplicitConversion(message)
        | FireError::UnsupportedOperation(message)
        | FireError::FrozenValue(message)
        | FireError::NumericOverflow(message)
        | FireError::UsedBeforeInitialized(message)
        | FireError::CannotIndexValue(message)
        | FireError::CannotSetIndex(message)
        | FireError::KeyNotFound(message)
        | FireError::InvalidMapKey(message)
        | FireError::DuplicateMapKey(message)
        | FireError::InvalidIteration(message)
        | FireError::UnknownField(message)
        | FireError::CannotCallValue(message) => message,

        other => {
            parts.push(Part::Category(FireDiagnostic::new(
                kind,
                format!("{:?}", other),
                None,
                position,
            )));
            return;
        }
    };

    parts.push(Part::Message(FireDiagnostic::new(
        kind, message, None, position,
    )));
}

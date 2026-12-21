use crate::core::*;
use crate::lexer::*;
use crate::parser::parser::*;

/// Consumes any number of empty statements (`;`), which are accepted and ignored.
pub fn skip_empty_statements(ptokens: &mut FirePeekablePositionedToken) {
    while let Some(token) = ptokens.peek() {
        match &token.value {
            FireToken::Semicolon => {
                ptokens.next();
            }
            _ => break,
        }
    }
}

/// Requires a `;` as the next token, terminating `what` (e.g. "return statement").
/// `position` should be the position of the last token of the terminated statement,
/// which is where the `;` is missing.
pub fn expect_semicolon(
    ptokens: &mut FirePeekablePositionedToken,
    what: &str,
    position: FirePosition,
) -> Result<(), FireError> {
    let found = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Semicolon => {
                ptokens.next();
                return Ok(());
            }
            other => describe_token(other),
        },
        None => "end of input".to_string(),
    };

    Err(syntax_error(
        format!("missing ';' after {}", what),
        format!("expected ';', found {}", found),
        position,
    ))
}

/// A syntax error with a short `message` and a `detail` saying what was
/// expected and found, or how to write it.
pub fn syntax_error(
    message: impl Into<String>,
    detail: impl Into<String>,
    position: FirePosition,
) -> FireError {
    FireError::syntax(message, Some(detail.into()), Some(position))
}

/// Turns an error from the statement parsers into the single syntax
/// diagnostic the host receives. An error without a position was found at the
/// end of the source, so it points at the last token.
pub fn finish_syntax_error(error: FireError, tokens: &[FirePositionedToken]) -> FireError {
    let mut diagnostics = FireDiagnostic::collect(FireDiagnosticKind::Syntax, error);

    let mut diagnostic = if diagnostics.is_empty() {
        FireDiagnostic::new(FireDiagnosticKind::Syntax, "invalid syntax", None, None)
    } else {
        diagnostics.remove(0)
    };

    if diagnostic.position.is_none() {
        diagnostic.position = tokens.last().map(|token| token.position.clone());

        if diagnostic.detail.is_none() {
            diagnostic.detail = Some("found end of input".to_string());
        }
    }

    FireError::Diagnostic(diagnostic)
}

/// Parses one statement with `parse` and, when the statement kind requires it,
/// the `;` that terminates it.
pub fn parse_terminated_statement(
    ptokens: &mut FirePeekablePositionedToken,
    parse: fn(&mut FirePeekablePositionedToken) -> Result<FirePositionedStatement, FireError>,
) -> Result<FirePositionedStatement, FireError> {
    let start = ptokens.clone();

    let statement = match parse(ptokens) {
        Ok(statement) => statement,
        Err(e) => return Err(e),
    };

    match statement_terminator_description(&statement.value) {
        Some(what) => {
            let position = match last_consumed_position(&start, ptokens) {
                Some(position) => position,
                None => statement.position.clone(),
            };

            match expect_semicolon(ptokens, what, position) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }
        }
        None => {}
    }

    Ok(statement)
}

/// Returns `None` for block statements (which are not terminated by `;`), and a
/// human-readable name for the statements that must end with `;`.
pub fn statement_terminator_description(statement: &FireStatement) -> Option<&'static str> {
    match statement {
        FireStatement::Block(_)
        | FireStatement::If(_)
        | FireStatement::Match(_)
        | FireStatement::While(_)
        | FireStatement::For(_)
        | FireStatement::ForEach(_)
        | FireStatement::Loop(_) => None,

        FireStatement::Declaration(FireBinded::Mutable(declaration))
        | FireStatement::Declaration(FireBinded::Immutable(declaration)) => {
            declaration_terminator_description(declaration)
        }

        FireStatement::Return(_) => Some("return statement"),
        FireStatement::Break => Some("'break'"),
        FireStatement::Continue => Some("'continue'"),
        FireStatement::Assign(_) => Some("assignment"),
        FireStatement::Expression(_) => Some("expression statement"),
    }
}

/// Returns `None` for block declarations (func, type, mod, oper), and a
/// human-readable name for the declarations that must end with `;`.
pub fn declaration_terminator_description(declaration: &FireDeclaration) -> Option<&'static str> {
    match declaration {
        FireDeclaration::Var(_) => Some("variable declaration"),
        FireDeclaration::Function(_)
        | FireDeclaration::Type(_)
        | FireDeclaration::Module(_)
        | FireDeclaration::Operation(_) => None,
    }
}

/// Position of the last token consumed from `start` to reach `current`.
pub fn last_consumed_position(
    start: &FirePeekablePositionedToken,
    current: &FirePeekablePositionedToken,
) -> Option<FirePosition> {
    let consumed = start.len().checked_sub(current.len())?;

    if consumed == 0 {
        return None;
    }

    start
        .clone()
        .nth(consumed - 1)
        .map(|token| token.position.clone())
}

pub fn describe_token(token: &FireToken) -> String {
    let text = match token {
        FireToken::Identifier(name) => return format!("identifier '{}'", name),
        FireToken::IntLiteral(v) => return format!("number '{}'", v),
        FireToken::UintLiteral(v) => return format!("number '{}u'", v),
        FireToken::ByteLiteral(v) => return format!("number '{}b'", v),
        FireToken::Float32Literal(v) => return format!("number '{}'", v),
        FireToken::Float64Literal(v) => return format!("number '{}f64'", v),
        FireToken::StringLiteral(_) => return "string literal".to_string(),

        FireToken::Nil => "nil",
        FireToken::Int => "int",
        FireToken::Uint => "uint",
        FireToken::Float32 => "f32",
        FireToken::Float64 => "f64",
        FireToken::String => "string",
        FireToken::Byte => "byte",
        FireToken::Bool => "bool",
        FireToken::Any => "any",
        FireToken::Type => "type",
        FireToken::As => "as",
        FireToken::Equals => "=",
        FireToken::Dot => ".",
        FireToken::Comma => ",",
        FireToken::Colon => ":",
        FireToken::Semicolon => ";",
        FireToken::RightParenthesis => ")",
        FireToken::LeftParenthesis => "(",
        FireToken::RightCurlyBrace => "}",
        FireToken::LeftCurlyBrace => "{",
        FireToken::RightBracket => "]",
        FireToken::LeftBracket => "[",
        FireToken::LessThan => "<",
        FireToken::GreaterThan => ">",
        FireToken::LessThanEquals => "<=",
        FireToken::GreaterThanEquals => ">=",
        FireToken::DoubleEquals => "==",
        FireToken::ExclamationEquals => "!=",
        FireToken::Plus => "+",
        FireToken::Minus => "-",
        FireToken::Asterisk => "*",
        FireToken::DoubleAsterisk => "**",
        FireToken::Slash => "/",
        FireToken::Percent => "%",
        FireToken::PlusEquals => "+=",
        FireToken::MinusEquals => "-=",
        FireToken::AsteriskEquals => "*=",
        FireToken::DoubleAsteriskEquals => "**=",
        FireToken::SlashEquals => "/=",
        FireToken::PercentEquals => "%=",
        FireToken::DoublePlus => "++",
        FireToken::DoubleMinus => "--",
        FireToken::DoubleDot => "..",
        FireToken::TripleDot => "...",
        FireToken::Ampersand => "&",
        FireToken::DoubleAmpersand => "&&",
        FireToken::Pipe => "|",
        FireToken::DoublePipe => "||",
        FireToken::Exclamation => "!",
        FireToken::Arrow => "->",
        FireToken::Var => "var",
        FireToken::Const => "const",
        FireToken::Func => "func",
        FireToken::Oper => "oper",
        FireToken::Mod => "mod",
        FireToken::Thread => "thread",
        FireToken::Vec => "vec",
        FireToken::Map => "map",
        FireToken::Match => "match",
        FireToken::Try => "try",
        FireToken::Return => "return",
        FireToken::If => "if",
        FireToken::Else => "else",
        FireToken::For => "for",
        FireToken::While => "while",
        FireToken::Loop => "loop",
        FireToken::Break => "break",
        FireToken::Continue => "continue",
        FireToken::True => "true",
        FireToken::False => "false",
    };

    format!("'{}'", text)
}

pub fn expect_identifier(
    ptokens: &mut FirePeekablePositionedToken,
    message: String,
    fallback_position: FirePosition,
) -> Result<FirePositioned<String>, FireError> {
    let token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                message,
                fallback_position,
            ));
        }
    };

    match &token.value {
        FireToken::Identifier(name) => Ok(FirePositioned {
            value: name.clone(),
            position: token.position.clone(),
        }),
        _ => Err(FireError::new_positioned_message(
            message,
            token.position.clone(),
        )),
    }
}

pub fn block_statements(
    statement: FirePositionedStatement,
    message: String,
) -> Result<Vec<FirePositionedStatement>, FireError> {
    match statement.value {
        FireStatement::Block(statements) => Ok(statements),
        _ => Err(FireError::new_positioned_message(
            message,
            statement.position,
        )),
    }
}

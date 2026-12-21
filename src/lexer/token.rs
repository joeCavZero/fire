use crate::core::diagnostic::*;
use crate::core::error::*;

#[derive(Clone, Debug)]
pub enum FireToken {
    Nil,
    Int,
    Uint,
    Float32,
    Float64,
    String,
    Byte,
    Bool,
    Any,

    Type,

    As,

    Equals,
    Dot,
    Comma,
    Colon,
    Semicolon,

    RightParenthesis,
    LeftParenthesis,
    RightCurlyBrace,
    LeftCurlyBrace,
    RightBracket,
    LeftBracket,

    LessThan,
    GreaterThan,
    LessThanEquals,
    GreaterThanEquals,
    DoubleEquals,
    ExclamationEquals,

    Plus,
    Minus,
    Asterisk,
    DoubleAsterisk,
    Slash,
    Percent,

    PlusEquals,
    MinusEquals,
    AsteriskEquals,
    DoubleAsteriskEquals,
    SlashEquals,
    PercentEquals,

    // `++` / `--`: only the statements `x++;` / `x--;` (sugar for `+= 1` / `-= 1`).
    // Always one token, so `--x`, `a--b` and `x+++y` are syntax errors.
    DoublePlus,
    DoubleMinus,

    DoubleDot,

    TripleDot,

    Ampersand,
    DoubleAmpersand,
    Pipe,
    DoublePipe,

    Exclamation,
    Arrow,

    Var,
    Const,
    Func,
    Oper,
    Mod,
    Thread,
    /// `vec`: the vector type.
    Vec,
    /// `map`: the map type.
    Map,
    Match,
    Try,
    Return,
    If,
    Else,

    For,
    While,
    Loop,

    Break,
    Continue,

    Identifier(String),

    // ( all numbers discards '_' ; needs to start with numbers (no underline at start))
    IntLiteral(isize),  // 1i, 2i 4_0i (i suffix) (discards '_')
    UintLiteral(usize), // 10u suffix u
    ByteLiteral(u8),    // 10b
    // dotted numbers are f32 by default
    Float32Literal(f32), // 1_._0 (1.0), 3.14, 3.33f32 (f32 suffix), 1.0__f32
    Float64Literal(f64), // the same as f32, but with f64 suffix

    StringLiteral(String),

    True,
    False,
}

impl FireToken {
    pub fn from_string(source: String) -> Result<Self, FireError> {
        let fixed = match source.as_str() {
            "nil" => Some(Self::Nil),
            "int" => Some(Self::Int),
            "uint" => Some(Self::Uint),

            "f32" => Some(Self::Float32),
            "f64" => Some(Self::Float64),

            "string" => Some(Self::String),
            "byte" => Some(Self::Byte),
            "bool" => Some(Self::Bool),
            "any" => Some(Self::Any),

            "type" => Some(Self::Type),

            "=" => Some(Self::Equals),
            "." => Some(Self::Dot),
            ":" => Some(Self::Colon),
            "," => Some(Self::Comma),
            ";" => Some(Self::Semicolon),

            "+" => Some(Self::Plus),
            "-" => Some(Self::Minus),
            "*" => Some(Self::Asterisk),
            "**" => Some(Self::DoubleAsterisk),
            "/" => Some(Self::Slash),
            "%" => Some(Self::Percent),

            "+=" => Some(Self::PlusEquals),
            "-=" => Some(Self::MinusEquals),
            "*=" => Some(Self::AsteriskEquals),
            "**=" => Some(Self::DoubleAsteriskEquals),
            "/=" => Some(Self::SlashEquals),
            "%=" => Some(Self::PercentEquals),

            "++" => Some(Self::DoublePlus),
            "--" => Some(Self::DoubleMinus),

            ".." => Some(Self::DoubleDot),

            "..." => Some(Self::TripleDot),

            "&" => Some(Self::Ampersand),
            "&&" => Some(Self::DoubleAmpersand),
            "|" => Some(Self::Pipe),
            "||" => Some(Self::DoublePipe),

            "!" => Some(Self::Exclamation),
            "->" => Some(Self::Arrow),

            "<" => Some(Self::LessThan),
            ">" => Some(Self::GreaterThan),
            "<=" => Some(Self::LessThanEquals),
            ">=" => Some(Self::GreaterThanEquals),

            "==" => Some(Self::DoubleEquals),
            "!=" => Some(Self::ExclamationEquals),

            "(" => Some(Self::LeftParenthesis),
            ")" => Some(Self::RightParenthesis),
            "{" => Some(Self::LeftCurlyBrace),
            "}" => Some(Self::RightCurlyBrace),
            "[" => Some(Self::LeftBracket),
            "]" => Some(Self::RightBracket),

            "var" => Some(Self::Var),
            "const" => Some(Self::Const),
            "func" => Some(Self::Func),
            "oper" => Some(Self::Oper),
            "thread" => Some(Self::Thread),
            "vec" => Some(Self::Vec),
            "map" => Some(Self::Map),
            "mod" => Some(Self::Mod),
            "match" => Some(Self::Match),
            "try" => Some(Self::Try),
            "return" => Some(Self::Return),
            "if" => Some(Self::If),
            "else" => Some(Self::Else),

            "as" => Some(Self::As),

            "for" => Some(Self::For),
            "while" => Some(Self::While),
            "loop" => Some(Self::Loop),

            "break" => Some(Self::Break),
            "continue" => Some(Self::Continue),

            "true" => Some(Self::True),
            "false" => Some(Self::False),

            _ => None,
        };

        if let Some(token) = fixed {
            return Ok(token);
        }

        if let Some(symbol) = source.chars().find(|c| *c == '^' || *c == '~') {
            return Err(lexical_error(
                format!("'{}' is not an operator in Fire", symbol),
                "there are no bitwise operators (use '**' for powers, '&', '|' and '!=' to combine bools)"
                    .to_string(),
            ));
        }

        match Self::parse_number_literal(&source) {
            Ok(Some(number_token)) => Ok(number_token),

            Ok(None) => {
                if Self::is_valid_identifier(&source) {
                    Ok(Self::Identifier(source))
                } else {
                    Err(lexical_error(
                        "invalid identifier",
                        format!("found '{}'", source),
                    ))
                }
            }

            Err(e) => Err(e),
        }
    }

    fn parse_number_literal(source: &str) -> Result<Option<Self>, FireError> {
        if !source.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return Ok(None);
        }

        let clean = source.replace('_', "");

        if clean.is_empty() {
            return Err(invalid_number(source, None));
        }

        if let Some(body) = clean.strip_suffix("f64") {
            return Self::parse_float64(body, source).map(Some);
        }

        if let Some(body) = clean.strip_suffix("f32") {
            return Self::parse_float32(body, source).map(Some);
        }

        if clean.contains('.') {
            return Self::parse_float32(&clean, source).map(Some);
        }

        if let Some(body) = clean.strip_suffix('i') {
            return match Self::parse_int::<isize>(body, source) {
                Ok(val) => Ok(Some(Self::IntLiteral(val))),
                Err(e) => Err(e),
            };
        }

        if let Some(body) = clean.strip_suffix('u') {
            return match Self::parse_int::<usize>(body, source) {
                Ok(val) => Ok(Some(Self::UintLiteral(val))),
                Err(e) => Err(e),
            };
        }

        if let Some(body) = clean.strip_suffix('b') {
            return match Self::parse_int::<u8>(body, source) {
                Ok(val) => Ok(Some(Self::ByteLiteral(val))),
                Err(e) => Err(e),
            };
        }

        if Self::is_digits(&clean) {
            return match clean.parse::<isize>() {
                Ok(val) => Ok(Some(Self::IntLiteral(val))),
                Err(e) => Err(invalid_number(source, Some(e.to_string()))),
            };
        }

        Err(invalid_number(source, None))
    }

    fn parse_int<T>(body: &str, original: &str) -> Result<T, FireError>
    where
        T: std::str::FromStr,
    {
        if !Self::is_digits(body) {
            return Err(invalid_number(original, None));
        }

        body.parse::<T>().map_err(|_| {
            invalid_number(
                original,
                Some("the value does not fit in its type".to_string()),
            )
        })
    }

    fn parse_float32(body: &str, original: &str) -> Result<Self, FireError> {
        if !Self::is_float_body(body) {
            return Err(invalid_number(original, None));
        }

        match body.parse::<f32>().map(Self::Float32Literal) {
            Ok(v) => Ok(v),
            Err(e) => Err(invalid_number(original, Some(e.to_string()))),
        }
    }

    fn parse_float64(body: &str, original: &str) -> Result<Self, FireError> {
        if !Self::is_float_body(body) {
            return Err(invalid_number(original, None));
        }

        match body.parse::<f64>().map(Self::Float64Literal) {
            Ok(v) => Ok(v),
            Err(e) => Err(invalid_number(original, Some(e.to_string()))),
        }
    }

    fn is_digits(s: &str) -> bool {
        !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
    }

    fn is_float_body(s: &str) -> bool {
        let Some((left, right)) = s.split_once('.') else {
            return false;
        };

        Self::is_digits(left) && right.chars().all(|c| c.is_ascii_digit())
    }

    pub fn new_string(string: String) -> Self {
        Self::StringLiteral(string)
    }

    fn is_identifier_start(c: char) -> bool {
        c == '_' || c.is_alphabetic()
    }

    fn is_identifier_continue(c: char) -> bool {
        c == '_' || c.is_alphanumeric()
    }

    fn is_valid_identifier(source: &str) -> bool {
        let mut chars = source.chars();

        let Some(first) = chars.next() else {
            return false;
        };

        if !Self::is_identifier_start(first) {
            return false;
        }

        chars.all(Self::is_identifier_continue)
    }
}

/// A lexical error without a position: `lex_source` adds the position of the
/// token.
fn lexical_error(message: impl Into<String>, detail: String) -> FireError {
    FireError::Diagnostic(FireDiagnostic::new(
        FireDiagnosticKind::Lexical,
        message,
        Some(detail),
        None,
    ))
}

fn invalid_number(source: &str, reason: Option<String>) -> FireError {
    let detail = match reason {
        Some(reason) => format!("found '{}': {}", source, reason),
        None => format!("found '{}'", source),
    };

    lexical_error("invalid number literal", detail)
}

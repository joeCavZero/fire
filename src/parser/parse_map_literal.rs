use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

/// `{key = value, ...}`: a map literal. `{` in an expression always starts a
/// map; objects only come from a type construction (`Point:{x = 1}`). Keys
/// are expressions: `{k = 1}` uses the value of `k`, `{"k" = 1}` a text key.
pub fn parse_map_literal(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => return Err(FireError::SyntaxError("expected '{'".to_string())),
    };

    match &open_token.value {
        FireToken::LeftCurlyBrace => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected '{'".to_string(),
                open_token.position.clone(),
            ));
        }
    }

    let mut entries = Vec::new();

    loop {
        match ptokens.peek() {
            Some(token) => match &token.value {
                FireToken::RightCurlyBrace => {
                    ptokens.next();
                    break;
                }
                _ => {}
            },
            None => {
                return Err(FireError::new_positioned_message(
                    "expected '}' to close the map literal".to_string(),
                    open_token.position.clone(),
                ));
            }
        }

        let key = match parse_expression(ptokens) {
            Ok(key) => key,
            Err(e) => {
                return Err(e);
            }
        };

        match ptokens.next() {
            Some(token) => match &token.value {
                FireToken::Equals => {}
                other => {
                    return Err(syntax_error(
                        "expected '=' after a map key",
                        format!(
                            "found {}; write entries as {{key = value}}",
                            describe_token(other)
                        ),
                        token.position.clone(),
                    ));
                }
            },
            None => {
                return Err(syntax_error(
                    "expected '=' after a map key",
                    "write entries as {key = value}",
                    key.position.clone(),
                ));
            }
        }

        let value = match parse_expression(ptokens) {
            Ok(value) => value,
            Err(e) => {
                return Err(e);
            }
        };

        entries.push(FireMapEntryLiteral { key, value });

        match ptokens.next() {
            Some(token) => match &token.value {
                FireToken::Comma => {}
                FireToken::RightCurlyBrace => break,
                other => {
                    return Err(syntax_error(
                        "expected ',' or '}' after a map entry",
                        format!("found {}", describe_token(other)),
                        token.position.clone(),
                    ));
                }
            },
            None => {
                return Err(FireError::new_positioned_message(
                    "expected '}' to close the map literal".to_string(),
                    open_token.position.clone(),
                ));
            }
        }
    }

    literal_expr(FireLiteral::Map(entries), open_token.position.clone())
}

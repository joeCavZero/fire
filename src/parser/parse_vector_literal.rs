use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;

pub fn parse_vector_literal(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected vector literal".to_string(),
            ));
        }
    };

    match &open_token.value {
        FireToken::LeftBracket => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected '['".to_string(),
                open_token.position.clone(),
            ));
        }
    }

    let mut values = Vec::new();

    loop {
        let token = match ptokens.peek() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    "expected ']'".to_string(),
                    open_token.position.clone(),
                ));
            }
        };

        match &token.value {
            FireToken::RightBracket => {
                ptokens.next();
                break;
            }
            _ => {}
        }

        let value = match parse_expression(ptokens) {
            Ok(expression) => expression,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_vector_literal".to_string(),
                )));
            }
        };

        values.push(value);

        let separator = match ptokens.next() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    "expected ',' or ']'".to_string(),
                    open_token.position.clone(),
                ));
            }
        };

        match &separator.value {
            FireToken::Comma => {}
            FireToken::RightBracket => break,
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected ',' or ']'".to_string(),
                    separator.position.clone(),
                ));
            }
        }
    }

    literal_expr(FireLiteral::Vector(values), open_token.position.clone())
}

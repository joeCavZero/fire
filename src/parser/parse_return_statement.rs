use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::consume_optional_semicolon;

pub fn parse_return_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let return_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected return statement".to_string(),
            ));
        }
    };

    match &return_token.value {
        FireToken::Return => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'return'".to_string(),
                return_token.position.clone(),
            ));
        }
    }

    let has_expression = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Semicolon | FireToken::RightCurlyBrace => false,
            _ => true,
        },
        None => false,
    };

    let value = if has_expression {
        match parse_expression(ptokens) {
            Ok(expression) => Some(expression),
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_return_statement".to_string(),
                )));
            }
        }
    } else {
        None
    };

    match consume_optional_semicolon(ptokens) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_return_statement".to_string(),
            )));
        }
    }

    Ok(FirePositioned {
        value: FireStatement::Return(value),
        position: return_token.position.clone(),
    })
}

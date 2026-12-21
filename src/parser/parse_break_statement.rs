use crate::core::*;
use crate::lexer::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::consume_optional_semicolon;

pub fn parse_break_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected 'break'".to_string()));
        }
    };

    match &token.value {
        FireToken::Break => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'break'".to_string(),
                token.position.clone(),
            ));
        }
    }

    match consume_optional_semicolon(ptokens) {
        Ok(_) => {}
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_break_statement".to_string(),
            )));
        }
    }

    Ok(FirePositioned {
        value: FireStatement::Break,
        position: token.position.clone(),
    })
}

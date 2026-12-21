use crate::core::*;
use crate::lexer::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::consume_optional_semicolon;

pub fn parse_continue_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected 'continue'".to_string()));
        }
    };

    match &token.value {
        FireToken::Continue => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'continue'".to_string(),
                token.position.clone(),
            ));
        }
    }

    match consume_optional_semicolon(ptokens) {
        Ok(_) => {}
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_continue_statement".to_string(),
            )));
        }
    }

    Ok(FirePositioned {
        value: FireStatement::Continue,
        position: token.position.clone(),
    })
}

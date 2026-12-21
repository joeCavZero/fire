use crate::core::*;
use crate::lexer::*;
use crate::parser::parser::*;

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

    Ok(FirePositioned {
        value: FireStatement::Continue,
        position: token.position.clone(),
    })
}

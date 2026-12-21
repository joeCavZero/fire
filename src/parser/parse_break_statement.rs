use crate::core::*;
use crate::lexer::*;
use crate::parser::parser::*;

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

    Ok(FirePositioned {
        value: FireStatement::Break,
        position: token.position.clone(),
    })
}

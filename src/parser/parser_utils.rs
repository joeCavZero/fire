use crate::core::*;
use crate::lexer::*;
use crate::parser::parser::*;

pub fn consume_optional_semicolon(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<(), FireError> {
    loop {
        let has_semicolon = match ptokens.peek() {
            Some(token) => match &token.value {
                FireToken::Semicolon => true,
                _ => false,
            },
            None => false,
        };

        if !has_semicolon {
            break;
        }

        match ptokens.next() {
            Some(_) => {}
            None => {
                return Err(FireError::SyntaxError("expected semicolon".to_string()));
            }
        }
    }

    Ok(())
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

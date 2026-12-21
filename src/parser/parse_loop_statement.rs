use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::block_statements;

pub fn parse_loop_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let loop_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected loop statement".to_string(),
            ));
        }
    };

    match &loop_token.value {
        FireToken::Loop => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'loop'".to_string(),
                loop_token.position.clone(),
            ));
        }
    }

    let body_statement = match parse_block_statement(ptokens) {
        Ok(statement) => statement,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_loop_statement".to_string(),
            )));
        }
    };

    let body = match block_statements(body_statement, "expected loop body".to_string()) {
        Ok(body) => body,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_loop_statement".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        value: FireStatement::Loop(body),
        position: loop_token.position.clone(),
    })
}

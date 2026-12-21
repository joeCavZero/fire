use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;

pub fn parse_while_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let while_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected while statement".to_string(),
            ));
        }
    };

    match &while_token.value {
        FireToken::While => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'while'".to_string(),
                while_token.position.clone(),
            ));
        }
    }

    let condition = match parse_expression(ptokens) {
        Ok(expression) => expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_while_statement".to_string(),
            )));
        }
    };

    match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::LeftCurlyBrace => {}
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected block after while condition".to_string(),
                    token.position.clone(),
                ));
            }
        },
        None => {
            return Err(FireError::new_positioned_message(
                "expected block after while condition".to_string(),
                condition.position.clone(),
            ));
        }
    }

    let body_statement = match parse_block_statement(ptokens) {
        Ok(statement) => statement,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_while_statement".to_string(),
            )));
        }
    };

    let body = match body_statement.value {
        FireStatement::Block(statements) => statements,
        _ => {
            return Err(FireError::new_positioned_message(
                "expected block after while condition".to_string(),
                body_statement.position.clone(),
            ));
        }
    };

    Ok(FirePositioned {
        value: FireStatement::While(FireWhileStatement { condition, body }),
        position: while_token.position.clone(),
    })
}

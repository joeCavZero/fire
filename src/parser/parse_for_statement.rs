use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parse_expression_statement::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

pub fn parse_for_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let for_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected for statement".to_string()));
        }
    };

    match &for_token.value {
        FireToken::For => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'for'".to_string(),
                for_token.position.clone(),
            ));
        }
    }

    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                "expected '('".to_string(),
                for_token.position.clone(),
            ));
        }
    };

    match &open_token.value {
        FireToken::LeftParenthesis => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected '('".to_string(),
                open_token.position.clone(),
            ));
        }
    }

    let initializer = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Semicolon => {
                ptokens.next();
                None
            }
            _ => {
                let parse_initializer = match &token.value {
                    FireToken::Const | FireToken::Var => parse_declaration_statement,
                    _ => parse_expression_statement,
                };

                let start = ptokens.clone();

                let statement = match parse_initializer(ptokens) {
                    Ok(statement) => statement,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_for_statement".to_string(),
                        )));
                    }
                };

                let position = match last_consumed_position(&start, ptokens) {
                    Some(position) => position,
                    None => statement.position.clone(),
                };

                match expect_semicolon(ptokens, "for initializer", position) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_for_statement".to_string(),
                        )));
                    }
                }

                Some(Box::new(statement))
            }
        },
        None => {
            return Err(FireError::new_positioned_message(
                "expected for initializer".to_string(),
                open_token.position.clone(),
            ));
        }
    };

    let condition = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Semicolon => {
                ptokens.next();
                None
            }
            _ => {
                let start = ptokens.clone();

                let expression = match parse_expression(ptokens) {
                    Ok(expression) => expression,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_for_statement".to_string(),
                        )));
                    }
                };

                let position = match last_consumed_position(&start, ptokens) {
                    Some(position) => position,
                    None => expression.position.clone(),
                };

                match expect_semicolon(ptokens, "for condition", position) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_for_statement".to_string(),
                        )));
                    }
                }

                Some(expression)
            }
        },
        None => {
            return Err(FireError::new_positioned_message(
                "expected for condition".to_string(),
                open_token.position.clone(),
            ));
        }
    };

    let increment = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::RightParenthesis => None,
            _ => match parse_expression_statement(ptokens) {
                Ok(statement) => Some(Box::new(statement)),
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_for_statement".to_string(),
                    )));
                }
            },
        },
        None => {
            return Err(FireError::new_positioned_message(
                "expected ')'".to_string(),
                open_token.position.clone(),
            ));
        }
    };

    if let Some(pptk) = ptokens.peek() {
        match pptk.value {
            FireToken::Semicolon => {
                ptokens.next();
            }
            _ => {}
        }
    }

    let close_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                "expected ')'".to_string(),
                open_token.position.clone(),
            ));
        }
    };

    match &close_token.value {
        FireToken::RightParenthesis => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected ')'".to_string(),
                close_token.position.clone(),
            ));
        }
    }

    let body_statement = match parse_block_statement(ptokens) {
        Ok(statement) => statement,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_for_statement".to_string(),
            )));
        }
    };

    let body = match block_statements(body_statement, "expected for body".to_string()) {
        Ok(body) => body,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_for_statement".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        value: FireStatement::For(FireForStatement {
            initializer,
            condition,
            increment,
            body,
        }),
        position: for_token.position.clone(),
    })
}

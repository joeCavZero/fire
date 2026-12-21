use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parse_expression_statement::*;
use crate::parser::parse_type_expression::*;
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

    // `for (` is the classic for, `for each` the for each loop.
    if let Some(token) = ptokens.peek() {
        if is_contextual_word(&token.value, "each") {
            ptokens.next();
            return parse_for_each_rest(ptokens, for_token.position.clone());
        }
    }

    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                "expected '(' or 'each' after 'for'".to_string(),
                for_token.position.clone(),
            ));
        }
    };

    match &open_token.value {
        FireToken::LeftParenthesis => {}
        other => {
            return Err(FireError::new_positioned_message(
                format!(
                    "expected '(' or 'each' after 'for', found {}: write 'for (init; condition; step) {{ }}' or 'for each v in values {{ }}'",
                    describe_token(other)
                ),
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

/// `each` and `in` are only words inside `for each`, never reserved names.
fn is_contextual_word(token: &FireToken, word: &str) -> bool {
    matches!(token, FireToken::Identifier(name) if name == word)
}

const FOR_EACH_SHAPE: &str = "write 'for each v in values { }' or 'for each i, v in values { }'";

fn parse_for_each_name(
    ptokens: &mut FirePeekablePositionedToken,
    position: FirePosition,
) -> Result<FireVariableName, FireError> {
    let token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                format!(
                    "expected a loop variable after 'for each': {}",
                    FOR_EACH_SHAPE
                ),
                position,
            ));
        }
    };

    let name = match &token.value {
        FireToken::Identifier(name) if name != "in" => FirePositioned {
            value: name.clone(),
            position: token.position.clone(),
        },
        other => {
            return Err(FireError::new_positioned_message(
                format!(
                    "expected a loop variable name, found {}: {}",
                    describe_token(other),
                    FOR_EACH_SHAPE
                ),
                token.position.clone(),
            ));
        }
    };

    let has_hint = matches!(ptokens.peek(), Some(token) if matches!(token.value, FireToken::Colon));

    let type_hint = if has_hint {
        ptokens.next();

        match parse_type_expression(ptokens) {
            Ok(type_hint) => Some(type_hint),
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing a for each type hint".to_string(),
                )));
            }
        }
    } else {
        None
    };

    Ok(FireVariableName { name, type_hint })
}

/// After `for each`: `v in xs { }` or `i, v in xs { }`.
fn parse_for_each_rest(
    ptokens: &mut FirePeekablePositionedToken,
    for_position: FirePosition,
) -> Result<FirePositionedStatement, FireError> {
    let mut names = Vec::new();

    loop {
        match parse_for_each_name(ptokens, for_position.clone()) {
            Ok(name) => names.push(name),
            Err(e) => return Err(e),
        }

        let token = match ptokens.next() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    format!("expected 'in' after the loop variables: {}", FOR_EACH_SHAPE),
                    for_position,
                ));
            }
        };

        match &token.value {
            FireToken::Comma => {
                if names.len() == 2 {
                    return Err(FireError::new_positioned_message(
                        format!(
                            "'for each' takes one or two variables (value, or position and value): {}",
                            FOR_EACH_SHAPE
                        ),
                        token.position.clone(),
                    ));
                }
            }
            value if is_contextual_word(value, "in") => break,
            other => {
                return Err(FireError::new_positioned_message(
                    format!(
                        "expected 'in' after the loop variables, found {}: {}",
                        describe_token(other),
                        FOR_EACH_SHAPE
                    ),
                    token.position.clone(),
                ));
            }
        }
    }

    let iterable = match parse_expression(ptokens) {
        Ok(expression) => expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing the for each iterable".to_string(),
            )));
        }
    };

    let body_statement = match parse_block_statement(ptokens) {
        Ok(statement) => statement,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_for_statement".to_string(),
            )));
        }
    };

    let body = match block_statements(body_statement, "expected for each body".to_string()) {
        Ok(body) => body,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_for_statement".to_string(),
            )));
        }
    };

    let value_name = names.pop().unwrap();
    let position_name = names.pop();

    Ok(FirePositioned {
        value: FireStatement::ForEach(FireForEachStatement {
            position_name,
            value_name,
            iterable,
            body,
        }),
        position: for_position,
    })
}

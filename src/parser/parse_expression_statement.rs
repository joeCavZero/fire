use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parse_type_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

pub fn parse_expression_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    parse_expression_or_assignment_statement(ptokens, true)
}

pub fn parse_expression_or_assignment_statement(
    ptokens: &mut FirePeekablePositionedToken,
    consume_semicolon: bool,
) -> Result<FirePositionedStatement, FireError> {
    let expression_start = ptokens.clone();
    let declaration_value = match parse_expression_before_as(ptokens) {
        Ok(expression) => expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression_statement".to_string(),
            )));
        }
    };

    let mut declaration_lookahead = ptokens.clone();

    let as_declaration = match declaration_lookahead.next() {
        Some(as_token) => match &as_token.value {
            FireToken::As => {
                let has_const = match declaration_lookahead.peek() {
                    Some(token) => matches!(&token.value, FireToken::Const),
                    None => false,
                };

                if has_const {
                    declaration_lookahead.next();
                }

                match declaration_lookahead.next() {
                    Some(name_token) => match &name_token.value {
                        FireToken::Identifier(_) => Some(as_token.clone()),
                        _ => None,
                    },
                    None => None,
                }
            }
            _ => None,
        },
        None => None,
    };

    match as_declaration {
        Some(as_token) => {
            match ptokens.next() {
                Some(_) => {}
                None => {
                    return Err(FireError::new_positioned_message(
                        "expected 'as' declaration".to_string(),
                        as_token.position.clone(),
                    ));
                }
            }

            let is_const = match ptokens.peek() {
                Some(token) => matches!(&token.value, FireToken::Const),
                None => false,
            };

            if is_const {
                ptokens.next();
            }

            let name = match crate::parser::parser_utils::expect_identifier(
                ptokens,
                "expected declaration name after 'as'".to_string(),
                as_token.position.clone(),
            ) {
                Ok(name) => name,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_expression_statement".to_string(),
                    )));
                }
            };

            let type_hint = match ptokens.peek() {
                Some(token) => match &token.value {
                    FireToken::Colon => {
                        ptokens.next();

                        match parse_type_expression(ptokens) {
                            Ok(type_expression) => Some(type_expression),
                            Err(e) => {
                                return Err(e.push(FireError::SyntaxError(
                                    "failed while parsing parse_expression_statement".to_string(),
                                )));
                            }
                        }
                    }
                    _ => None,
                },
                None => None,
            };

            if consume_semicolon {
                match consume_optional_semicolon(ptokens) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_expression_statement".to_string(),
                        )));
                    }
                }
            }

            let position = declaration_value.position.clone();

            let declaration = FirePositioned {
                value: FireAsDeclaration {
                    name,
                    type_hint,
                    value: declaration_value,
                },
                position: as_token.position.clone(),
            };

            let binded_declaration = if is_const {
                FireBinded::Immutable(FireDeclaration::As(declaration))
            } else {
                FireBinded::Mutable(FireDeclaration::As(declaration))
            };

            return Ok(FirePositioned {
                value: FireStatement::Declaration(binded_declaration),
                position,
            });
        }
        None => {}
    }

    *ptokens = expression_start;
    let expression = match parse_expression(ptokens) {
        Ok(expression) => expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression_statement".to_string(),
            )));
        }
    };

    let position = expression.position.clone();

    let assignment_token = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Equals
            | FireToken::PlusEquals
            | FireToken::MinusEquals
            | FireToken::AsteriskEquals
            | FireToken::SlashEquals
            | FireToken::DoubleAsteriskEquals
            | FireToken::PercentEquals => Some((*token).clone()),
            _ => None,
        },
        None => None,
    };

    let value = if assignment_token.is_some() {
        ptokens.next();
        Some(match parse_expression(ptokens) {
            Ok(value) => value,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_expression_statement".to_string(),
                )));
            }
        })
    } else {
        None
    };

    if consume_semicolon {
        match consume_optional_semicolon(ptokens) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_expression_statement".to_string(),
                )));
            }
        }
    }

    let statement = match (assignment_token, value) {
        (Some(token), Some(value)) => {
            if !is_assignable(&expression.value) {
                return Err(FireError::new_positioned_message(
                    "invalid assignment target".to_string(),
                    expression.position.clone(),
                ));
            }

            let assignment = match token.value {
                FireToken::Equals => FireAssignStatement::Assign {
                    target: expression,
                    value,
                },
                FireToken::PlusEquals => FireAssignStatement::AddAssign {
                    target: expression,
                    value,
                },
                FireToken::MinusEquals => FireAssignStatement::SubtractAssign {
                    target: expression,
                    value,
                },
                FireToken::AsteriskEquals => FireAssignStatement::MultiplyAssign {
                    target: expression,
                    value,
                },
                FireToken::SlashEquals => FireAssignStatement::DivideAssign {
                    target: expression,
                    value,
                },
                FireToken::DoubleAsteriskEquals => FireAssignStatement::PowerAssign {
                    target: expression,
                    value,
                },
                FireToken::PercentEquals => FireAssignStatement::RemainderAssign {
                    target: expression,
                    value,
                },
                _ => {
                    return Err(FireError::new_positioned_message(
                        "expected assignment operator".to_string(),
                        token.position.clone(),
                    ));
                }
            };

            FireStatement::Assign(assignment)
        }
        _ => FireStatement::Expression(expression),
    };

    Ok(FirePositioned {
        value: statement,
        position,
    })
}

fn is_assignable(expression: &FireExpression) -> bool {
    matches!(
        expression,
        FireExpression::Identifier(_)
            | FireExpression::AttributeAccess(_)
            | FireExpression::MemberAccess(_)
            | FireExpression::Index(_)
    )
}

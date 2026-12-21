use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

/// Parses, without the terminating `;` (see `parse_statement`):
///
/// - an expression statement: `f(x)`
/// - an assignment: `a, p.x, v[i], m:n = x, y` and `a, b += x, y` (every compound operator)
/// - an `as` declaration: `expr as [const] a [: T] (, b [: T])*`, which is sugar for
///   `var a, b = expr` (or `const a, b = expr`): `a` receives the value, the other names nil.
pub fn parse_expression_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let first = match parse_expression_before_as_declaration(ptokens) {
        Ok(expression) => expression,
        Err(e) => return Err(with_context(e)),
    };

    let position = first.position.clone();

    if is_next(ptokens, |token| matches!(token, FireToken::As)) {
        return parse_as_declaration(ptokens, first);
    }

    let mut targets = vec![first];

    while is_next(ptokens, |token| matches!(token, FireToken::Comma)) {
        ptokens.next();

        let target = match parse_expression_before_as_declaration(ptokens) {
            Ok(expression) => expression,
            Err(e) => return Err(with_context(e)),
        };

        if is_next(ptokens, |token| matches!(token, FireToken::As)) {
            return Err(FireError::new_positioned_message(
                "an 'as' declaration takes a single value: write 'value as a, b;'".to_string(),
                target.position.clone(),
            ));
        }

        targets.push(target);
    }

    let operator_token = match ptokens.peek() {
        Some(token) => match assign_operator_from_token(&token.value) {
            Some(operator) => Some((operator, (*token).clone())),
            None => None,
        },
        None => None,
    };

    let (operator, operator_token) = match operator_token {
        Some(operator) => operator,
        None => {
            if targets.len() > 1 {
                let found = match ptokens.peek() {
                    Some(token) => describe_token(&token.value),
                    None => "end of input".to_string(),
                };

                return Err(FireError::new_positioned_message(
                    format!(
                        "expected '=' or a compound assignment after a list of targets, found {}",
                        found
                    ),
                    position,
                ));
            }

            let expression = match targets.pop() {
                Some(expression) => expression,
                None => {
                    return Err(FireError::new_positioned_message(
                        "expected expression".to_string(),
                        position,
                    ));
                }
            };

            return Ok(FirePositioned {
                value: FireStatement::Expression(expression),
                position,
            });
        }
    };

    ptokens.next();

    for target in &targets {
        if !is_assignable(&target.value) {
            return Err(FireError::new_positioned_message(
                "invalid assignment target: expected a name, 'object.field', 'vector[index]' or 'module:member'"
                    .to_string(),
                target.position.clone(),
            ));
        }
    }

    let values = match parse_expression_list(ptokens) {
        Ok(values) => values,
        Err(e) => return Err(with_context(e)),
    };

    if operator == FireAssignOperator::Assign {
        match check_value_count(targets.len(), &values) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
    } else if values.len() != targets.len() {
        return Err(FireError::new_positioned_message(
            format!(
                "compound assignment needs one value per target: {} {} but {} {}",
                targets.len(),
                if targets.len() == 1 {
                    "target"
                } else {
                    "targets"
                },
                values.len(),
                if values.len() == 1 { "value" } else { "values" },
            ),
            operator_token.position.clone(),
        ));
    }

    Ok(FirePositioned {
        value: FireStatement::Assign(FireAssignStatement {
            operator,
            targets,
            values,
        }),
        position,
    })
}

fn parse_as_declaration(
    ptokens: &mut FirePeekablePositionedToken,
    value: FirePositionedExpression,
) -> Result<FirePositionedStatement, FireError> {
    let as_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                "expected 'as'".to_string(),
                value.position.clone(),
            ));
        }
    };

    let is_const = is_next(ptokens, |token| matches!(token, FireToken::Const));

    if is_const {
        ptokens.next();
    }

    let names = match parse_variable_names(ptokens, as_token.position.clone()) {
        Ok(names) => names,
        Err(e) => return Err(with_context(e)),
    };

    // The statement terminator is checked by `parse_statement`; checked here too
    // so the message names the 'as' declaration.
    let last_name_position = match names.last() {
        Some(last) => last.name.position.clone(),
        None => as_token.position.clone(),
    };

    match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Semicolon => {}
            other => {
                return Err(FireError::new_positioned_message(
                    format!(
                        "missing ';' after 'as' declaration: expected ';', found {}",
                        describe_token(other)
                    ),
                    last_name_position,
                ));
            }
        },
        None => {
            return Err(FireError::new_positioned_message(
                "missing ';' after 'as' declaration: expected ';', found end of input".to_string(),
                last_name_position,
            ));
        }
    }

    let position = value.position.clone();

    let declaration = FireDeclaration::Var(FirePositioned {
        value: FireVariablesDeclaration {
            names,
            values: vec![value],
        },
        position: as_token.position.clone(),
    });

    let binded = if is_const {
        FireBinded::Immutable(declaration)
    } else {
        FireBinded::Mutable(declaration)
    };

    Ok(FirePositioned {
        value: FireStatement::Declaration(binded),
        position,
    })
}

fn assign_operator_from_token(token: &FireToken) -> Option<FireAssignOperator> {
    match token {
        FireToken::Equals => Some(FireAssignOperator::Assign),
        FireToken::PlusEquals => Some(FireAssignOperator::Add),
        FireToken::MinusEquals => Some(FireAssignOperator::Subtract),
        FireToken::AsteriskEquals => Some(FireAssignOperator::Multiply),
        FireToken::SlashEquals => Some(FireAssignOperator::Divide),
        FireToken::DoubleAsteriskEquals => Some(FireAssignOperator::Power),
        FireToken::PercentEquals => Some(FireAssignOperator::Remainder),
        _ => None,
    }
}

fn is_next(ptokens: &mut FirePeekablePositionedToken, test: fn(&FireToken) -> bool) -> bool {
    match ptokens.peek() {
        Some(token) => test(&token.value),
        None => false,
    }
}

fn with_context(e: FireError) -> FireError {
    e.push(FireError::SyntaxError(
        "failed while parsing parse_expression_statement".to_string(),
    ))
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

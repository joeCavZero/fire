use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_type_declaration_statement::*;
use crate::parser::parser::*;

pub fn parse_type_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedTypeExpression, FireError> {
    match parse_primary_type_expression(ptokens) {
        Ok(type_expression) => Ok(type_expression),
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_expression".to_string(),
            )));
        }
    }
}

fn parse_primary_type_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedTypeExpression, FireError> {
    let token = match ptokens.peek() {
        Some(token) => (*token).clone(),
        None => {
            return Err(FireError::SyntaxError(
                "expected type expression".to_string(),
            ));
        }
    };

    match &token.value {
        FireToken::Nil => parse_builtin_type(ptokens, FireTypeExpression::Nil),
        FireToken::Int => parse_builtin_type(ptokens, FireTypeExpression::Int),
        FireToken::Uint => parse_builtin_type(ptokens, FireTypeExpression::Uint),
        FireToken::Float32 => parse_builtin_type(ptokens, FireTypeExpression::Float32),
        FireToken::Float64 => parse_builtin_type(ptokens, FireTypeExpression::Float64),
        FireToken::Byte => parse_builtin_type(ptokens, FireTypeExpression::Byte),
        FireToken::Bool => parse_builtin_type(ptokens, FireTypeExpression::Bool),
        FireToken::String => parse_builtin_type(ptokens, FireTypeExpression::String),
        FireToken::Any => parse_builtin_type(ptokens, FireTypeExpression::Any),

        FireToken::Type => parse_type_type_expression(ptokens),
        FireToken::Mod => parse_builtin_type(ptokens, FireTypeExpression::Module),
        FireToken::Func => parse_builtin_type(ptokens, FireTypeExpression::Function),
        FireToken::Oper => parse_builtin_type(ptokens, FireTypeExpression::Operation),
        FireToken::Thread => parse_builtin_type(ptokens, FireTypeExpression::Thread),

        FireToken::LeftBracket => parse_vector_type_expression(ptokens),

        FireToken::Identifier(_) => {
            let expression = match parse_custom_type_expression(ptokens) {
                Ok(expression) => expression,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_type_expression".to_string(),
                    )));
                }
            };

            match reject_invalid_custom_type_tail(ptokens) {
                Ok(_) => {}
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_type_expression".to_string(),
                    )));
                }
            }

            Ok(FirePositioned {
                value: FireTypeExpression::Custom(Box::new(expression)),
                position: token.position.clone(),
            })
        }

        _ => Err(FireError::new_positioned_message(
            "expected type expression".to_string(),
            token.position.clone(),
        )),
    }
}

fn parse_builtin_type(
    ptokens: &mut FirePeekablePositionedToken,
    type_expression: FireTypeExpression,
) -> Result<FirePositionedTypeExpression, FireError> {
    let token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected type expression".to_string(),
            ));
        }
    };

    Ok(FirePositioned {
        value: type_expression,
        position: token.position.clone(),
    })
}

fn parse_custom_type_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let first_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected custom type".to_string()));
        }
    };

    let first_name = match &first_token.value {
        FireToken::Identifier(name) => FirePositioned {
            value: name.clone(),
            position: first_token.position.clone(),
        },
        _ => {
            return Err(FireError::new_positioned_message(
                "expected custom type name".to_string(),
                first_token.position.clone(),
            ));
        }
    };

    let mut expression = FirePositioned {
        value: FireExpression::Identifier(first_name),
        position: first_token.position.clone(),
    };

    expression = match parse_custom_type_colon_chain(ptokens, expression) {
        Ok(v) => v,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_expression".to_string(),
            )));
        }
    };

    Ok(expression)
}

fn parse_custom_type_colon_chain(
    ptokens: &mut FirePeekablePositionedToken,
    left: FirePositionedExpression,
) -> Result<FirePositionedExpression, FireError> {
    let has_colon = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Colon => true,
            _ => false,
        },
        None => false,
    };

    if !has_colon {
        return Ok(left);
    }

    ptokens.next();

    let name_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                "expected type member name after ':'".to_string(),
                left.position.clone(),
            ));
        }
    };

    let name = match &name_token.value {
        FireToken::Identifier(name) => FirePositioned {
            value: name.clone(),
            position: name_token.position.clone(),
        },
        _ => {
            return Err(FireError::new_positioned_message(
                "expected type member name after ':'".to_string(),
                name_token.position.clone(),
            ));
        }
    };

    let expression = FirePositioned {
        value: FireExpression::MemberAccess(FireMemberAccessExpression {
            object: Box::new(left),
            name,
        }),
        position: name_token.position.clone(),
    };

    let has_another_colon = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Colon => true,
            _ => false,
        },
        None => false,
    };

    if has_another_colon {
        return parse_custom_type_colon_chain(ptokens, expression);
    }

    Ok(expression)
}

fn reject_invalid_custom_type_tail(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<(), FireError> {
    let token = match ptokens.peek() {
        Some(token) => token,
        None => return Ok(()),
    };

    match &token.value {
        FireToken::Dot => Err(FireError::new_positioned_message(
            "'.' is not allowed in type expressions; use ':' for module type access".to_string(),
            token.position.clone(),
        )),
        FireToken::LeftParenthesis => Err(FireError::new_positioned_message(
            "function call is not allowed in type expressions".to_string(),
            token.position.clone(),
        )),
        _ => Ok(()),
    }
}

pub fn type_expression_from_token(token: &FireToken) -> Option<FireTypeExpression> {
    match token {
        FireToken::Nil => Some(FireTypeExpression::Nil),
        FireToken::Int => Some(FireTypeExpression::Int),
        FireToken::Uint => Some(FireTypeExpression::Uint),
        FireToken::Float32 => Some(FireTypeExpression::Float32),
        FireToken::Float64 => Some(FireTypeExpression::Float64),
        FireToken::Byte => Some(FireTypeExpression::Byte),
        FireToken::Bool => Some(FireTypeExpression::Bool),
        FireToken::String => Some(FireTypeExpression::String),
        FireToken::Any => Some(FireTypeExpression::Any),
        FireToken::Type => Some(FireTypeExpression::Type),
        FireToken::Mod => Some(FireTypeExpression::Module),
        FireToken::Func => Some(FireTypeExpression::Function),
        FireToken::Thread => Some(FireTypeExpression::Thread),
        FireToken::Oper => Some(FireTypeExpression::Operation),
        _ => None,
    }
}

fn parse_vector_type_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedTypeExpression, FireError> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected '['".to_string()));
        }
    };

    let inner = match parse_type_expression(ptokens) {
        Ok(type_expression) => type_expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_expression".to_string(),
            )));
        }
    };

    let close_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                "expected ']'".to_string(),
                open_token.position.clone(),
            ));
        }
    };

    match &close_token.value {
        FireToken::RightBracket => Ok(FirePositioned {
            value: FireTypeExpression::Vector(Box::new(inner)),
            position: open_token.position.clone(),
        }),
        _ => Err(FireError::new_positioned_message(
            "expected ']'".to_string(),
            close_token.position.clone(),
        )),
    }
}

fn parse_type_type_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedTypeExpression, FireError> {
    let type_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected 'type'".to_string()));
        }
    };

    match &type_token.value {
        FireToken::Type => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'type'".to_string(),
                type_token.position.clone(),
            ));
        }
    }

    let is_literal_shape = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::LessThan | FireToken::LeftCurlyBrace => true,
            _ => false,
        },
        None => false,
    };

    if !is_literal_shape {
        return Ok(FirePositioned {
            value: FireTypeExpression::Type,
            position: type_token.position.clone(),
        });
    }

    let supers = Vec::new();

    let (fields, functions) = match parse_type_members(ptokens) {
        Ok(members) => members,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_expression".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        value: FireTypeExpression::Custom(Box::new(FirePositioned {
            value: FireExpression::Literal(FirePositioned {
                value: FireLiteral::Type(FireTypeLiteral {
                    supers,
                    fields,
                    functions,
                }),
                position: type_token.position.clone(),
            }),
            position: type_token.position.clone(),
        })),
        position: type_token.position.clone(),
    })
}

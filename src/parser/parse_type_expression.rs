use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_type_declaration_statement::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

/// A type value: `int`, `string`, `vec`, `map`, `type`, `Point`, `geo:Point`...
/// Used by `as`, `type T` values and anywhere a type is evaluated. Container
/// types are opaque here: `vec` and `map` take no item types (that detail is
/// only written in type hints, see `parse_type_hint`).
pub fn parse_type_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedTypeExpression, FireError> {
    let type_expression = match parse_primary_type_expression(ptokens) {
        Ok(type_expression) => type_expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_expression".to_string(),
            )));
        }
    };

    match reject_type_value_suffix(ptokens, &type_expression.value) {
        Ok(()) => Ok(type_expression),
        Err(e) => Err(e),
    }
}

pub const MAP_CALL_MESSAGE: &str = "'map(K, V)' is not a type: 'as' and is/impls use plain 'map' (a type hint can say 'map[K -> V]')";

/// `int[]`, `vec[int]`, `map[K -> V]` and `map(K, V)` are not type values.
pub fn reject_type_value_suffix(
    ptokens: &mut FirePeekablePositionedToken,
    base: &FireTypeExpression,
) -> Result<(), FireError> {
    let token = match ptokens.peek() {
        Some(token) => (*token).clone(),
        None => return Ok(()),
    };

    let message = match (&token.value, base) {
        (FireToken::LeftBracket, FireTypeExpression::Vector) => {
            "'vec[T]' is only written in type hints; 'as' and is/impls use plain 'vec'"
        }
        (FireToken::LeftBracket, FireTypeExpression::Map) => {
            "'map[K -> V]' is only written in type hints; 'as' and is/impls use plain 'map'"
        }
        (FireToken::LeftParenthesis, FireTypeExpression::Map) => MAP_CALL_MESSAGE,
        (FireToken::LeftBracket, _) => {
            "'T[]' is not a type: a vector is 'vec' (a type hint can say 'vec[T]')"
        }
        _ => return Ok(()),
    };

    Err(FireError::new_positioned_message(
        message.to_string(),
        token.position.clone(),
    ))
}

/// A type hint: one or more alternatives separated by '|'
/// (`int|string`), where each alternative is a type, `vec`, `vec[T]`, `map`
/// or `map[K -> V]` (`K`, `V` and `T` are type hints themselves).
pub fn parse_type_hint(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedTypeHint, FireError> {
    let first = match parse_type_hint_alternative(ptokens) {
        Ok(hint) => hint,
        Err(e) => return Err(e),
    };

    let mut alternatives = vec![first];

    while matches!(
        ptokens.peek().map(|token| &token.value),
        Some(FireToken::Pipe)
    ) {
        ptokens.next();

        match parse_type_hint_alternative(ptokens) {
            Ok(hint) => alternatives.push(hint),
            Err(e) => return Err(e),
        }
    }

    if alternatives.len() == 1 {
        return Ok(alternatives.pop().unwrap());
    }

    let position = alternatives[0].position.clone();

    Ok(FirePositioned {
        value: FireTypeHint::Union(alternatives),
        position,
    })
}

fn expect_hint_token(
    ptokens: &mut FirePeekablePositionedToken,
    expected: FireToken,
    message: &str,
    position: &FirePosition,
) -> Result<(), FireError> {
    match ptokens.next() {
        Some(token)
            if std::mem::discriminant(&token.value) == std::mem::discriminant(&expected) =>
        {
            Ok(())
        }
        Some(token) => Err(FireError::new_positioned_message(
            format!("{}, found {}", message, describe_token(&token.value)),
            token.position.clone(),
        )),
        None => Err(FireError::new_positioned_message(
            message.to_string(),
            position.clone(),
        )),
    }
}

fn parse_type_hint_alternative(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedTypeHint, FireError> {
    let token = match ptokens.peek() {
        Some(token) => (*token).clone(),
        None => return Err(FireError::SyntaxError("expected a type hint".to_string())),
    };

    let followed_by_bracket = matches!(
        token_after_current(ptokens).map(|next| next.value),
        Some(FireToken::LeftBracket)
    );

    match &token.value {
        FireToken::Vec if followed_by_bracket => {
            ptokens.next();
            ptokens.next();

            let item = match parse_type_hint(ptokens) {
                Ok(item) => item,
                Err(e) => return Err(e),
            };

            match expect_hint_token(
                ptokens,
                FireToken::RightBracket,
                "expected ']' to close 'vec[T]'",
                &token.position,
            ) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }

            Ok(FirePositioned {
                value: FireTypeHint::Vector(Box::new(item)),
                position: token.position.clone(),
            })
        }

        FireToken::Map if followed_by_bracket => {
            ptokens.next();
            ptokens.next();

            let key = match parse_type_hint(ptokens) {
                Ok(key) => key,
                Err(e) => return Err(e),
            };

            match expect_hint_token(
                ptokens,
                FireToken::Arrow,
                "expected '->' between the key and value types of 'map[K -> V]'",
                &token.position,
            ) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }

            let value = match parse_type_hint(ptokens) {
                Ok(value) => value,
                Err(e) => return Err(e),
            };

            match expect_hint_token(
                ptokens,
                FireToken::RightBracket,
                "expected ']' to close 'map[K -> V]'",
                &token.position,
            ) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }

            Ok(FirePositioned {
                value: FireTypeHint::Map(Box::new(key), Box::new(value)),
                position: token.position.clone(),
            })
        }

        FireToken::Map
            if matches!(
                token_after_current(ptokens).map(|next| next.value),
                Some(FireToken::LeftParenthesis)
            ) =>
        {
            Err(FireError::new_positioned_message(
                "'map(K, V)' is not used: a type hint writes 'map[K -> V]'".to_string(),
                token.position.clone(),
            ))
        }

        _ => match parse_type_expression(ptokens) {
            Ok(type_expression) => Ok(FirePositioned {
                position: type_expression.position.clone(),
                value: FireTypeHint::Type(type_expression.value),
            }),
            Err(e) => Err(e),
        },
    }
}

/// The token after the next one, without consuming anything.
fn token_after_current(ptokens: &FirePeekablePositionedToken) -> Option<FirePositionedToken> {
    let mut lookahead = ptokens.clone();
    lookahead.next();
    lookahead.next().cloned()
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
        FireToken::Vec => parse_builtin_type(ptokens, FireTypeExpression::Vector),
        FireToken::Map => parse_builtin_type(ptokens, FireTypeExpression::Map),

        FireToken::LeftBracket => Err(FireError::new_positioned_message(
            "'[T]' is not a type (it is a vector holding the type T): the vector type is 'vec' (a type hint can say 'vec[T]')"
                .to_string(),
            token.position.clone(),
        )),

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
        FireToken::Vec => Some(FireTypeExpression::Vector),
        FireToken::Map => Some(FireTypeExpression::Map),
        _ => None,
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

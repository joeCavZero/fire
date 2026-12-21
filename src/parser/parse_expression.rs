use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_function_literal::*;
use crate::parser::parse_function_params::*;
use crate::parser::parse_map_literal::*;
use crate::parser::parse_module_literal::*;
use crate::parser::parse_object_fields::*;
use crate::parser::parse_operation_literal::*;
use crate::parser::parse_type_expression::*;
use crate::parser::parse_type_literal::*;
use crate::parser::parse_vector_literal::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

pub fn parse_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    parse_expression_bp(ptokens, 0, false)
}

/// Parses the first part of an expression statement (`statement_level`): stops
/// before an `as` that starts an `as` declaration (`expr as name, ...;`) and
/// before a `++` / `--`, which the statement parser handles. Any other `as`
/// converts, and `++` / `--` anywhere else are syntax errors.
pub fn parse_statement_level_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    parse_expression_bp(ptokens, 0, true)
}

fn parse_expression_bp(
    ptokens: &mut FirePeekablePositionedToken,
    min_bp: u8,
    statement_level: bool,
) -> Result<FirePositionedExpression, FireError> {
    let mut left = match parse_prefix_expression(ptokens, statement_level) {
        Ok(expr) => expr,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression".to_string(),
            )));
        }
    };

    loop {
        if let Some(token) = ptokens.peek() {
            if is_increment_token(&token.value) {
                if statement_level {
                    break;
                }

                return Err(FireError::new_positioned_message(
                    format!(
                        "{} can only be used as a statement ('x{};'), not inside an expression",
                        describe_token(&token.value),
                        increment_text(&token.value)
                    ),
                    token.position.clone(),
                ));
            }
        }

        // An identifier (or `oper` literal) right after a complete expression is
        // always an infix operation call: `a is b`. Statements end only at ';'.
        let operation_token = match ptokens.peek() {
            Some(token) => match &token.value {
                FireToken::Identifier(_) | FireToken::Oper => Some((*token).clone()),
                _ => None,
            },
            None => None,
        };

        if let Some(operation_token) = operation_token {
            let operation_bp = OPERATION_BP;

            if operation_bp < min_bp {
                break;
            }

            let operation = match parse_infix_operation_expression(ptokens) {
                Ok(operation) => operation,
                Err(e) => {
                    return Err(e.push(infix_operation_hint(&operation_token)).push(
                        FireError::SyntaxError("failed while parsing parse_expression".to_string()),
                    ));
                }
            };

            let right = match parse_expression_bp(ptokens, operation_bp + 1, statement_level) {
                Ok(expression) => expression,
                Err(e) => {
                    return Err(e.push(infix_operation_hint(&operation_token)).push(
                        FireError::SyntaxError("failed while parsing parse_expression".to_string()),
                    ));
                }
            };

            let position = left.position.clone();

            left = FirePositioned {
                value: FireExpression::OperationCall {
                    left: Box::new(left),
                    operation: Box::new(operation),
                    right: Box::new(right),
                },
                position,
            };

            continue;
        }

        let operator_token = match ptokens.peek() {
            Some(token) => (*token).clone(),
            None => break,
        };

        let op = match binary_operator_from_token(&operator_token.value) {
            Some(op) => op,
            None => break,
        };

        let is_as = match &op {
            FireBinaryOperator::As => true,
            _ => false,
        };

        if is_as && statement_level && is_as_declaration_ahead(ptokens) {
            break;
        }

        let (left_bp, right_bp) = binary_binding_power(&op);

        if left_bp < min_bp {
            break;
        }

        ptokens.next();

        if is_as {
            let target = match parse_conversion_target(ptokens, &operator_token) {
                Ok(target) => target,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_expression".to_string(),
                    )));
                }
            };

            let position = left.position.clone();

            left = FirePositioned {
                value: FireExpression::Binary {
                    left: Box::new(left),
                    operator: op,
                    right: Box::new(target),
                },
                position,
            };

            continue;
        }

        let right = match parse_expression_bp(ptokens, right_bp, statement_level) {
            Ok(expr) => expr,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_expression".to_string(),
                )));
            }
        };

        let pos = left.position.clone();

        if is_equality_operator(&op) {
            if let Some(error) = equality_chain_error(ptokens) {
                return Err(error);
            }
        }

        if is_ordering_operator(&op) && is_next_ordering(ptokens) {
            left = match parse_comparison_chain(ptokens, left, op, right, right_bp, statement_level)
            {
                Ok(chain) => chain,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_expression".to_string(),
                    )));
                }
            };

            continue;
        }

        left = FirePositioned {
            value: FireExpression::Binary {
                left: Box::new(left),
                operator: op,
                right: Box::new(right),
            },
            position: pos,
        };
    }

    Ok(left)
}

fn parse_prefix_expression(
    ptokens: &mut FirePeekablePositionedToken,
    statement_level: bool,
) -> Result<FirePositionedExpression, FireError> {
    let token = match ptokens.peek() {
        Some(t) => *t,
        None => {
            return Err(FireError::SyntaxError("expected expression".to_string()));
        }
    };

    match &token.value {
        FireToken::DoublePlus => Err(FireError::new_positioned_message(
            "'++' is not a prefix operator: write the statement 'x++;'".to_string(),
            token.position.clone(),
        )),

        FireToken::DoubleMinus => Err(FireError::new_positioned_message(
            "'--' is not a prefix operator: write the statement 'x--;', or '-(-x)' for a double negation"
                .to_string(),
            token.position.clone(),
        )),

        FireToken::Minus => {
            ptokens.next();

            let value = match parse_expression_bp(ptokens, UNARY_OPERAND_BP, statement_level) {
                Ok(expr) => expr,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_expression".to_string(),
                    )));
                }
            };

            Ok(FirePositioned {
                value: FireExpression::Unary {
                    operator: FireUnaryOperator::Negate,
                    value: Box::new(value),
                },
                position: token.position.clone(),
            })
        }

        FireToken::Exclamation => {
            ptokens.next();

            let value = match parse_expression_bp(ptokens, UNARY_OPERAND_BP, statement_level) {
                Ok(expr) => expr,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_expression".to_string(),
                    )));
                }
            };

            Ok(FirePositioned {
                value: FireExpression::Unary {
                    operator: FireUnaryOperator::Not,
                    value: Box::new(value),
                },
                position: token.position.clone(),
            })
        }

        FireToken::Try => {
            ptokens.next();

            let value = match parse_try_call(ptokens, token) {
                Ok(expression) => expression,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_expression".to_string(),
                    )));
                }
            };

            let has_else = match ptokens.peek() {
                Some(next) => match &next.value {
                    FireToken::Else => true,
                    _ => false,
                },
                None => false,
            };

            // The fallback is a unary expression: `try f() else 0 == 0` is
            // `(try f() else 0) == 0`. Use parentheses for anything larger.
            let elsing = if has_else {
                ptokens.next();

                match parse_prefix_expression(ptokens, false) {
                    Ok(expression) => Some(Box::new(expression)),
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_expression".to_string(),
                        )));
                    }
                }
            } else {
                None
            };

            Ok(FirePositioned {
                value: FireExpression::Try {
                    value: Box::new(value),
                    elsing,
                },
                position: token.position.clone(),
            })
        }

        _ => parse_postfix_expression(ptokens),
    }
}

const TRY_CALL_MESSAGE: &str =
    "'try' must be followed by a call: 'try f()', 'try obj.method()' or 'try a op b'";

/// Parses what follows `try`: a postfix expression that ends in a function or
/// method call, or an infix operation call whose operands are postfix
/// expressions (`try a op b`). Nothing else is accepted, so `try f() == 1` is
/// `(try f()) == 1`.
fn parse_try_call(
    ptokens: &mut FirePeekablePositionedToken,
    try_token: &FirePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let value_position = match ptokens.peek() {
        Some(token) => token.position.clone(),
        None => {
            return Err(FireError::new_positioned_message(
                format!("{}, found the end of the source", TRY_CALL_MESSAGE),
                try_token.position.clone(),
            ));
        }
    };

    let value = match parse_postfix_expression(ptokens) {
        Ok(value) => value,
        Err(e) => {
            return Err(e.push(FireError::new_positioned_message(
                TRY_CALL_MESSAGE.to_string(),
                value_position,
            )));
        }
    };

    let operation_token = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Identifier(_) | FireToken::Oper => Some((*token).clone()),
            _ => None,
        },
        None => None,
    };

    if let Some(operation_token) = operation_token {
        let operation = match parse_infix_operation_expression(ptokens) {
            Ok(operation) => operation,
            Err(e) => return Err(e.push(infix_operation_hint(&operation_token))),
        };

        let right = match parse_postfix_expression(ptokens) {
            Ok(right) => right,
            Err(e) => return Err(e.push(infix_operation_hint(&operation_token))),
        };

        let position = value.position.clone();

        return Ok(FirePositioned {
            value: FireExpression::OperationCall {
                left: Box::new(value),
                operation: Box::new(operation),
                right: Box::new(right),
            },
            position,
        });
    }

    match &value.value {
        FireExpression::FuncCall { .. } | FireExpression::MethodCall { .. } => Ok(value),
        _ => Err(FireError::new_positioned_message(
            TRY_CALL_MESSAGE.to_string(),
            value.position.clone(),
        )),
    }
}

fn parse_postfix_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let mut expr = match parse_primary_expression(ptokens) {
        Ok(expr) => expr,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression".to_string(),
            )));
        }
    };

    loop {
        let token = match ptokens.peek() {
            Some(t) => *t,
            None => break,
        };

        match &token.value {
            FireToken::LeftParenthesis => {
                if let FireExpression::Type(type_expression) = &expr.value {
                    if let FireTypeExpression::Map = type_expression.value {
                        return Err(FireError::new_positioned_message(
                            MAP_CALL_MESSAGE.to_string(),
                            token.position.clone(),
                        ));
                    }
                }

                expr = match parse_func_call_expression(ptokens, expr) {
                    Ok(expression) => expression,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_expression".to_string(),
                        )));
                    }
                };
            }

            FireToken::Dot => {
                expr = match parse_dot_expression(ptokens, expr) {
                    Ok(expression) => expression,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_expression".to_string(),
                        )));
                    }
                };
            }

            FireToken::Colon => {
                expr = match parse_colon_func_call_expression(ptokens, expr) {
                    Ok(expression) => expression,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_expression".to_string(),
                        )));
                    }
                };
            }

            FireToken::LeftBracket => {
                // `int[]`, `Point[]`, `vec[int]`, `map[K -> V]`: not type values.
                if is_type_value(&expr.value) || is_empty_brackets_ahead(ptokens) {
                    let base = match &expr.value {
                        FireExpression::Type(type_expression) => type_expression.value.clone(),
                        _ => FireTypeExpression::Any,
                    };

                    return Err(match reject_type_value_suffix(ptokens, &base) {
                        Err(e) => e,
                        Ok(()) => FireError::SyntaxError("unexpected '['".to_string()),
                    });
                }

                expr = match parse_index_expression(ptokens, expr) {
                    Ok(expression) => expression,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_expression".to_string(),
                        )));
                    }
                };
            }

            _ => break,
        }
    }

    Ok(expr)
}

fn parse_primary_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let is_function_literal = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Func => match token_after_current(ptokens) {
                Some(token) => match &token.value {
                    FireToken::LeftParenthesis => true,
                    _ => false,
                },
                None => false,
            },
            _ => false,
        },
        None => false,
    };

    if is_function_literal {
        return parse_function_literal(ptokens);
    }

    let primary_token = match ptokens.peek() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected expression".to_string()));
        }
    };

    match &primary_token.value {
        FireToken::Type => {
            let is_literal = match token_after_current(ptokens) {
                Some(token) => match &token.value {
                    FireToken::Colon | FireToken::LeftCurlyBrace => true,
                    _ => false,
                },
                None => false,
            };

            if is_literal {
                return parse_type_literal(ptokens);
            }

            return parse_type_value_expression(ptokens);
        }
        FireToken::Mod => {
            let is_literal = match token_after_current(ptokens) {
                Some(token) => match &token.value {
                    FireToken::LeftCurlyBrace => true,
                    _ => false,
                },
                None => false,
            };

            if is_literal {
                return parse_module_literal(ptokens);
            }
        }
        FireToken::LeftBracket => return parse_vector_literal(ptokens),
        FireToken::LeftCurlyBrace => return parse_map_literal(ptokens),
        FireToken::Oper => {
            let is_literal = match token_after_current(ptokens) {
                Some(token) => match &token.value {
                    FireToken::LeftParenthesis => true,
                    _ => false,
                },
                None => false,
            };

            if is_literal {
                return parse_operation_literal(ptokens);
            }
        }
        _ => {}
    }

    if let Some(expression) = parse_bare_type_value_expression(ptokens) {
        return Ok(expression);
    }

    let token = match ptokens.next() {
        Some(t) => t,
        None => {
            return Err(FireError::SyntaxError("expected expression".to_string()));
        }
    };

    match &token.value {
        FireToken::Nil => literal_expr(FireLiteral::Nil, token.position.clone()),

        FireToken::IntLiteral(v) => literal_expr(FireLiteral::Int(*v), token.position.clone()),
        FireToken::UintLiteral(v) => literal_expr(FireLiteral::Uint(*v), token.position.clone()),
        FireToken::ByteLiteral(v) => literal_expr(FireLiteral::Byte(*v), token.position.clone()),

        FireToken::Float32Literal(v) => {
            literal_expr(FireLiteral::Float32(*v), token.position.clone())
        }
        FireToken::Float64Literal(v) => {
            literal_expr(FireLiteral::Float64(*v), token.position.clone())
        }

        FireToken::True => literal_expr(FireLiteral::Bool(true), token.position.clone()),
        FireToken::False => literal_expr(FireLiteral::Bool(false), token.position.clone()),

        FireToken::StringLiteral(s) => {
            literal_expr(FireLiteral::String(s.clone()), token.position.clone())
        }

        // TODO: Custom type names and value names share the Identifier token. Enforce the
        // `type Name` rule for custom types during name resolution, where the binding kind is
        // known; the parser cannot reject a bare custom type without rejecting normal values.
        FireToken::Identifier(s) => Ok(FirePositioned {
            value: FireExpression::Identifier(FirePositioned {
                value: s.clone(),
                position: token.position.clone(),
            }),
            position: token.position.clone(),
        }),

        FireToken::LeftParenthesis => {
            let expr = match parse_expression(ptokens) {
                Ok(expr) => expr,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_expression".to_string(),
                    )));
                }
            };

            let close = match ptokens.next() {
                Some(t) => t,
                None => {
                    return Err(FireError::new_positioned_message(
                        "expected ')'".to_string(),
                        token.position.clone(),
                    ));
                }
            };

            match &close.value {
                FireToken::RightParenthesis => Ok(expr),
                _ => Err(FireError::new_positioned_message(
                    "expected ')'".to_string(),
                    close.position.clone(),
                )),
            }
        }

        _ => Err(FireError::new_positioned_message(
            "expected expression".to_string(),
            token.position.clone(),
        )),
    }
}

fn parse_bare_type_value_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Option<FirePositionedExpression> {
    let token = match ptokens.peek() {
        Some(token) => (*token).clone(),
        None => return None,
    };

    let type_expression = match &token.value {
        FireToken::Int => FireTypeExpression::Int,
        FireToken::Uint => FireTypeExpression::Uint,
        FireToken::Float32 => FireTypeExpression::Float32,
        FireToken::Float64 => FireTypeExpression::Float64,
        FireToken::Byte => FireTypeExpression::Byte,
        FireToken::Bool => FireTypeExpression::Bool,
        FireToken::String => FireTypeExpression::String,
        FireToken::Any => FireTypeExpression::Any,
        FireToken::Mod => FireTypeExpression::Module,
        FireToken::Func => FireTypeExpression::Function,
        FireToken::Oper => FireTypeExpression::Operation,
        FireToken::Thread => FireTypeExpression::Thread,
        FireToken::Vec => FireTypeExpression::Vector,
        FireToken::Map => FireTypeExpression::Map,
        _ => return None,
    };

    ptokens.next();

    Some(FirePositioned {
        value: FireExpression::Type(FirePositioned {
            value: type_expression,
            position: token.position.clone(),
        }),
        position: token.position.clone(),
    })
}

fn parse_type_value_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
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

    let type_expression = match parse_type_expression(ptokens) {
        Ok(type_expression) => type_expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing type value expression".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        value: FireExpression::Type(type_expression),
        position: type_token.position.clone(),
    })
}

pub fn literal_expr(
    literal: FireLiteral,
    position: FirePosition,
) -> Result<FirePositionedExpression, FireError> {
    Ok(FirePositioned {
        value: FireExpression::Literal(FirePositioned {
            value: literal,
            position: position.clone(),
        }),
        position,
    })
}

pub fn binary_operator_from_token(token: &FireToken) -> Option<FireBinaryOperator> {
    match token {
        FireToken::Plus => Some(FireBinaryOperator::Add),
        FireToken::Minus => Some(FireBinaryOperator::Subtract),
        FireToken::Asterisk => Some(FireBinaryOperator::Multiply),
        FireToken::Slash => Some(FireBinaryOperator::Divide),
        FireToken::DoubleAsterisk => Some(FireBinaryOperator::Power),
        FireToken::Percent => Some(FireBinaryOperator::Remainder),

        FireToken::DoubleDot => Some(FireBinaryOperator::Concat),

        FireToken::Ampersand => Some(FireBinaryOperator::NonShortCircuitAnd),
        FireToken::DoubleAmpersand => Some(FireBinaryOperator::ShortCircuitAnd),
        FireToken::Pipe => Some(FireBinaryOperator::NonShortCircuitOr),
        FireToken::DoublePipe => Some(FireBinaryOperator::ShortCircuitOr),

        FireToken::DoubleEquals => Some(FireBinaryOperator::Equals),
        FireToken::ExclamationEquals => Some(FireBinaryOperator::NotEquals),
        FireToken::GreaterThan => Some(FireBinaryOperator::GreaterThan),
        FireToken::GreaterThanEquals => Some(FireBinaryOperator::GreaterEqualsThan),
        FireToken::LessThan => Some(FireBinaryOperator::LessThan),
        FireToken::LessThanEquals => Some(FireBinaryOperator::LessEqualsThan),

        FireToken::As => Some(FireBinaryOperator::As),

        _ => None,
    }
}

/// The ordering comparisons, the only ones that chain: `a < b <= c`.
fn is_ordering_operator(operator: &FireBinaryOperator) -> bool {
    matches!(
        operator,
        FireBinaryOperator::GreaterThan
            | FireBinaryOperator::GreaterEqualsThan
            | FireBinaryOperator::LessThan
            | FireBinaryOperator::LessEqualsThan
    )
}

fn is_equality_operator(operator: &FireBinaryOperator) -> bool {
    matches!(
        operator,
        FireBinaryOperator::Equals | FireBinaryOperator::NotEquals
    )
}

fn is_next_ordering(ptokens: &mut FirePeekablePositionedToken) -> bool {
    match ptokens.peek() {
        Some(token) => match binary_operator_from_token(&token.value) {
            Some(operator) => is_ordering_operator(&operator),
            None => false,
        },
        None => false,
    }
}

/// `a == b == c` (or any mix of `==` / `!=`) is an error: write
/// `(a == b) == c` or `a == b & b == c`.
fn equality_chain_error(ptokens: &mut FirePeekablePositionedToken) -> Option<FireError> {
    let token = match ptokens.peek() {
        Some(token) => *token,
        None => return None,
    };

    match binary_operator_from_token(&token.value) {
        Some(operator) if is_equality_operator(&operator) => {}
        _ => return None,
    }

    Some(FireError::new_positioned_message(
        format!(
            "{} cannot follow another '==' or '!=': equality comparisons do not chain. Write '(a == b) == c' to compare the result, or 'a == b & b == c' to compare all three",
            describe_token(&token.value)
        ),
        token.position.clone(),
    ))
}

/// Continues `first operator second` with every following ordering
/// comparison: `a < b <= c > d` becomes one `ComparisonChain`.
fn parse_comparison_chain(
    ptokens: &mut FirePeekablePositionedToken,
    first: FirePositionedExpression,
    operator: FireBinaryOperator,
    second: FirePositionedExpression,
    operand_bp: u8,
    statement_level: bool,
) -> Result<FirePositionedExpression, FireError> {
    let position = first.position.clone();
    let mut operands = vec![first, second];
    let mut operators = vec![operator];

    while is_next_ordering(ptokens) {
        let operator = match ptokens.next() {
            Some(token) => match binary_operator_from_token(&token.value) {
                Some(operator) => operator,
                None => break,
            },
            None => break,
        };

        let operand = match parse_expression_bp(ptokens, operand_bp, statement_level) {
            Ok(operand) => operand,
            Err(e) => return Err(e),
        };

        operators.push(operator);
        operands.push(operand);
    }

    Ok(FirePositioned {
        position,
        value: FireExpression::ComparisonChain {
            operands,
            operators,
        },
    })
}

fn binary_binding_power(op: &FireBinaryOperator) -> (u8, u8) {
    match op {
        FireBinaryOperator::ShortCircuitOr | FireBinaryOperator::NonShortCircuitOr => (2, 3),
        FireBinaryOperator::ShortCircuitAnd | FireBinaryOperator::NonShortCircuitAnd => (4, 5),

        FireBinaryOperator::Equals | FireBinaryOperator::NotEquals => (6, 7),

        FireBinaryOperator::GreaterThan
        | FireBinaryOperator::GreaterEqualsThan
        | FireBinaryOperator::LessThan
        | FireBinaryOperator::LessEqualsThan => (8, 9),

        // Infix operation calls (`a is b`) sit at OPERATION_BP, between the
        // ordering comparisons and `..`.
        FireBinaryOperator::Concat => (10, 10),

        FireBinaryOperator::Add | FireBinaryOperator::Subtract => (11, 12),

        FireBinaryOperator::Multiply
        | FireBinaryOperator::Divide
        | FireBinaryOperator::Remainder => (13, 14),

        FireBinaryOperator::Power => (16, 15),

        FireBinaryOperator::As => (15, 16),
    }
}

fn parse_func_call_expression(
    ptokens: &mut FirePeekablePositionedToken,
    function: FirePositionedExpression,
) -> Result<FirePositionedExpression, FireError> {
    let position = function.position.clone();
    let args = match parse_function_params(ptokens) {
        Ok(args) => args,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        value: FireExpression::FuncCall(FireFuncCallExpression {
            function: Box::new(function),
            args,
        }),
        position,
    })
}

fn parse_dot_expression(
    ptokens: &mut FirePeekablePositionedToken,
    object: FirePositionedExpression,
) -> Result<FirePositionedExpression, FireError> {
    let dot_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected '.'".to_string()));
        }
    };

    let name = match crate::parser::parser_utils::expect_identifier(
        ptokens,
        "expected attribute name".to_string(),
        dot_token.position.clone(),
    ) {
        Ok(name) => name,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression".to_string(),
            )));
        }
    };

    let position = object.position.clone();
    let has_call = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::LeftParenthesis => true,
            _ => false,
        },
        None => false,
    };

    if has_call {
        let args = match parse_function_params(ptokens) {
            Ok(args) => args,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_expression".to_string(),
                )));
            }
        };

        Ok(FirePositioned {
            value: FireExpression::MethodCall(FireMethodCallExpression {
                object: Box::new(object),
                method: name,
                args,
            }),
            position,
        })
    } else {
        Ok(FirePositioned {
            value: FireExpression::AttributeAccess(FireAttributeAccessExpression {
                object: Box::new(object),
                name,
            }),
            position,
        })
    }
}

fn parse_colon_func_call_expression(
    ptokens: &mut FirePeekablePositionedToken,
    module: FirePositionedExpression,
) -> Result<FirePositionedExpression, FireError> {
    let colon_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected ':'".to_string()));
        }
    };

    let is_object = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::LeftCurlyBrace | FireToken::LessThan => true,
            _ => false,
        },
        None => false,
    };

    if is_object {
        let open_token = match ptokens.next() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    "expected '{'".to_string(),
                    colon_token.position.clone(),
                ));
            }
        };

        let fields = match parse_object_fields(ptokens, open_token.position.clone()) {
            Ok(fields) => fields,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_expression".to_string(),
                )));
            }
        };

        let position = module.position.clone();

        return Ok(FirePositioned {
            value: FireExpression::ObjectConstruction(FireObjectConstructionExpression {
                object_type: Box::new(module),
                fields,
            }),
            position,
        });
    }

    let name = match crate::parser::parser_utils::expect_identifier(
        ptokens,
        "expected module function name".to_string(),
        colon_token.position.clone(),
    ) {
        Ok(name) => name,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression".to_string(),
            )));
        }
    };

    let position = module.position.clone();
    let member = FirePositioned {
        value: FireExpression::MemberAccess(FireMemberAccessExpression {
            object: Box::new(module),
            name,
        }),
        position: position.clone(),
    };

    let has_call = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::LeftParenthesis => true,
            _ => false,
        },
        None => false,
    };

    if !has_call {
        return Ok(member);
    }

    let args = match parse_function_params(ptokens) {
        Ok(args) => args,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        value: FireExpression::FuncCall(FireFuncCallExpression {
            function: Box::new(member),
            args,
        }),
        position,
    })
}

/// `[` immediately followed by `]`.
fn is_empty_brackets_ahead(ptokens: &FirePeekablePositionedToken) -> bool {
    let mut lookahead = ptokens.clone();

    match lookahead.next() {
        Some(token) if matches!(token.value, FireToken::LeftBracket) => {}
        _ => return false,
    }

    matches!(
        lookahead.next().map(|token| &token.value),
        Some(FireToken::RightBracket)
    )
}

fn is_type_value(expression: &FireExpression) -> bool {
    matches!(expression, FireExpression::Type(_))
}

fn parse_index_expression(
    ptokens: &mut FirePeekablePositionedToken,
    object: FirePositionedExpression,
) -> Result<FirePositionedExpression, FireError> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected '['".to_string()));
        }
    };

    let index = match parse_expression(ptokens) {
        Ok(expression) => expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_expression".to_string(),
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
        FireToken::RightBracket => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected ']'".to_string(),
                close_token.position.clone(),
            ));
        }
    }

    let position = object.position.clone();

    Ok(FirePositioned {
        value: FireExpression::Index(FireIndexExpression {
            object: Box::new(object),
            index: Box::new(index),
        }),
        position,
    })
}

fn parse_infix_operation_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let is_literal = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Oper => true,
            _ => false,
        },
        None => false,
    };

    if is_literal {
        return parse_operation_literal(ptokens);
    }

    let first_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected operation name".to_string(),
            ));
        }
    };

    let name = match &first_token.value {
        FireToken::Identifier(name) => FirePositioned {
            value: name.clone(),
            position: first_token.position.clone(),
        },
        _ => {
            return Err(FireError::new_positioned_message(
                "expected operation name".to_string(),
                first_token.position.clone(),
            ));
        }
    };

    let mut operation = FirePositioned {
        value: FireExpression::Identifier(name),
        position: first_token.position.clone(),
    };

    loop {
        let has_colon = match ptokens.peek() {
            Some(token) => match &token.value {
                FireToken::Colon => true,
                _ => false,
            },
            None => false,
        };

        if !has_colon {
            break;
        }

        ptokens.next();

        let part = match crate::parser::parser_utils::expect_identifier(
            ptokens,
            "expected operation name after ':'".to_string(),
            first_token.position.clone(),
        ) {
            Ok(part) => part,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_expression".to_string(),
                )));
            }
        };

        let position = operation.position.clone();

        operation = FirePositioned {
            value: FireExpression::MemberAccess(FireMemberAccessExpression {
                object: Box::new(operation),
                name: part,
            }),
            position,
        };
    }

    Ok(operation)
}

/// Context added when the operands of an infix operation fail to parse: the
/// usual cause is a missing ';' before a statement that starts with an identifier.
fn infix_operation_hint(operation_token: &FirePositionedToken) -> FireError {
    let what = describe_token(&operation_token.value);

    FireError::new_positioned_message(
        format!(
            "{} after an expression is read as an infix operation; if it starts a new statement, add ';' before it",
            what
        ),
        operation_token.position.clone(),
    )
}

pub fn is_increment_token(token: &FireToken) -> bool {
    matches!(token, FireToken::DoublePlus | FireToken::DoubleMinus)
}

fn increment_text(token: &FireToken) -> &'static str {
    match token {
        FireToken::DoubleMinus => "--",
        _ => "++",
    }
}

/// The target of a conversion (`value as T`) is always a type expression:
/// `as int`, `as vec`, `as map`, `as Point`, `as geometry:Point`.
fn parse_conversion_target(
    ptokens: &mut FirePeekablePositionedToken,
    as_token: &FirePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    if ptokens.peek().is_none() {
        return Err(FireError::new_positioned_message(
            "expected a type after 'as'".to_string(),
            as_token.position.clone(),
        ));
    }

    let target = match parse_type_expression(ptokens) {
        Ok(target) => target,
        Err(e) => {
            return Err(e.push(FireError::new_positioned_message(
                "expected a type after 'as'".to_string(),
                as_token.position.clone(),
            )));
        }
    };

    if let FireTypeExpression::Type = &target.value {
        let followed_by_type = match ptokens.peek() {
            Some(token) => {
                type_expression_from_token(&token.value).is_some()
                    || matches!(
                        &token.value,
                        FireToken::Identifier(_) | FireToken::LeftBracket
                    )
            }
            None => false,
        };

        if followed_by_type {
            return Err(FireError::new_positioned_message(
                "a conversion target is written without 'type': use 'value as T', not 'value as type T'"
                    .to_string(),
                target.position.clone(),
            ));
        }
    }

    Ok(FirePositioned {
        position: target.position.clone(),
        value: FireExpression::Type(target),
    })
}

/// True when the tokens ahead are `as [const] name [: T] (, name [: T])*`
/// followed by the end of the statement (';', '}' or end of input).
fn is_as_declaration_ahead(ptokens: &FirePeekablePositionedToken) -> bool {
    let mut lookahead = ptokens.clone();

    let as_token = match lookahead.next() {
        Some(token) => match &token.value {
            FireToken::As => token,
            _ => return false,
        },
        None => return false,
    };

    if matches!(lookahead.peek().map(|t| &t.value), Some(FireToken::Const)) {
        lookahead.next();
    }

    match parse_variable_names(&mut lookahead, as_token.position.clone()) {
        Ok(_) => {}
        Err(_) => return false,
    }

    match lookahead.peek() {
        Some(token) => matches!(
            &token.value,
            FireToken::Semicolon | FireToken::RightCurlyBrace
        ),
        None => true,
    }
}

fn token_after_current<'a>(
    ptokens: &FirePeekablePositionedToken<'a>,
) -> Option<&'a FirePositionedToken> {
    let mut lookahead = ptokens.clone();

    match lookahead.next() {
        Some(_) => {}
        None => return None,
    }

    match lookahead.next() {
        Some(token) => Some(token),
        None => None,
    }
}

/// Minimum binding power of the operand of a prefix `-` / `!`: it takes `**`
/// (`-a ** 2` is `-(a ** 2)`) but stops before `as` (`-1 as uint` is
/// `(-1) as uint`), whose left binding power is lower.
const UNARY_OPERAND_BP: u8 = 16;

/// Binding power of an infix operation call (`a is b`): tighter than every
/// comparison, looser than `..` and arithmetic. Its right operand is parsed at
/// `OPERATION_BP + 1`.
const OPERATION_BP: u8 = 9;

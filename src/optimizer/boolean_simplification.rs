use crate::core::*;
use crate::parser::*;

pub fn simplify_expression(
    expression: FirePositionedExpression,
) -> Result<FirePositionedExpression, FireError> {
    let position = expression.position.clone();

    match expression.value {
        FireExpression::Unary { operator, value } => simplify_unary(operator, *value, position),

        FireExpression::Binary {
            left,
            operator,
            right,
        } => simplify_binary(*left, operator, *right, position),

        value => Ok(FirePositioned { position, value }),
    }
}

fn simplify_unary(
    operator: FireUnaryOperator,
    value: FirePositionedExpression,
    position: FirePosition,
) -> Result<FirePositionedExpression, FireError> {
    match operator {
        FireUnaryOperator::Not => {
            match bool_literal_value(&value) {
                Some(v) => {
                    return Ok(bool_literal_expression(!v, position));
                }

                None => {}
            }

            match value.value {
                FireExpression::Unary {
                    operator: FireUnaryOperator::Not,
                    value: inner,
                } => {
                    if is_known_bool_expression(&inner.value) {
                        return Ok(*inner);
                    }

                    Ok(FirePositioned {
                        position,
                        value: FireExpression::Unary {
                            operator: FireUnaryOperator::Not,
                            value: Box::new(FirePositioned {
                                position: value.position,
                                value: FireExpression::Unary {
                                    operator: FireUnaryOperator::Not,
                                    value: inner,
                                },
                            }),
                        },
                    })
                }

                value => Ok(FirePositioned {
                    position: position.clone(),
                    value: FireExpression::Unary {
                        operator: FireUnaryOperator::Not,
                        value: Box::new(FirePositioned {
                            position: position.clone(),
                            value,
                        }),
                    },
                }),
            }
        }

        FireUnaryOperator::Negate => Ok(FirePositioned {
            position,
            value: FireExpression::Unary {
                operator: FireUnaryOperator::Negate,
                value: Box::new(value),
            },
        }),
    }
}

fn simplify_binary(
    left: FirePositionedExpression,
    operator: FireBinaryOperator,
    right: FirePositionedExpression,
    position: FirePosition,
) -> Result<FirePositionedExpression, FireError> {
    match operator {
        FireBinaryOperator::ShortCircuitAnd => simplify_short_circuit_and(left, right, position),

        FireBinaryOperator::ShortCircuitOr => simplify_short_circuit_or(left, right, position),

        FireBinaryOperator::NonShortCircuitAnd => {
            simplify_non_short_circuit_and(left, right, position)
        }

        FireBinaryOperator::NonShortCircuitOr => {
            simplify_non_short_circuit_or(left, right, position)
        }

        FireBinaryOperator::Equals => simplify_bool_equals(left, right, position, false),

        FireBinaryOperator::NotEquals => simplify_bool_equals(left, right, position, true),

        _ => Ok(FirePositioned {
            position,
            value: FireExpression::Binary {
                left: Box::new(left),
                operator,
                right: Box::new(right),
            },
        }),
    }
}

fn simplify_short_circuit_and(
    left: FirePositionedExpression,
    right: FirePositionedExpression,
    position: FirePosition,
) -> Result<FirePositionedExpression, FireError> {
    match bool_literal_value(&left) {
        Some(false) => {
            return Ok(bool_literal_expression(false, position));
        }

        Some(true) => {
            if is_known_bool_expression(&right.value) {
                return Ok(right);
            }
        }

        None => {}
    }

    match bool_literal_value(&right) {
        Some(true) => {
            if is_known_bool_expression(&left.value) {
                return Ok(left);
            }
        }

        _ => {}
    }

    Ok(FirePositioned {
        position,
        value: FireExpression::Binary {
            left: Box::new(left),
            operator: FireBinaryOperator::ShortCircuitAnd,
            right: Box::new(right),
        },
    })
}

fn simplify_short_circuit_or(
    left: FirePositionedExpression,
    right: FirePositionedExpression,
    position: FirePosition,
) -> Result<FirePositionedExpression, FireError> {
    match bool_literal_value(&left) {
        Some(true) => {
            return Ok(bool_literal_expression(true, position));
        }

        Some(false) => {
            if is_known_bool_expression(&right.value) {
                return Ok(right);
            }
        }

        None => {}
    }

    match bool_literal_value(&right) {
        Some(false) => {
            if is_known_bool_expression(&left.value) {
                return Ok(left);
            }
        }

        _ => {}
    }

    Ok(FirePositioned {
        position,
        value: FireExpression::Binary {
            left: Box::new(left),
            operator: FireBinaryOperator::ShortCircuitOr,
            right: Box::new(right),
        },
    })
}

fn simplify_non_short_circuit_and(
    left: FirePositionedExpression,
    right: FirePositionedExpression,
    position: FirePosition,
) -> Result<FirePositionedExpression, FireError> {
    match bool_literal_value(&left) {
        Some(true) => {
            if is_known_bool_expression(&right.value) {
                return Ok(right);
            }
        }

        _ => {}
    }

    match bool_literal_value(&right) {
        Some(true) => {
            if is_known_bool_expression(&left.value) {
                return Ok(left);
            }
        }

        _ => {}
    }

    Ok(FirePositioned {
        position,
        value: FireExpression::Binary {
            left: Box::new(left),
            operator: FireBinaryOperator::NonShortCircuitAnd,
            right: Box::new(right),
        },
    })
}

fn simplify_non_short_circuit_or(
    left: FirePositionedExpression,
    right: FirePositionedExpression,
    position: FirePosition,
) -> Result<FirePositionedExpression, FireError> {
    match bool_literal_value(&left) {
        Some(false) => {
            if is_known_bool_expression(&right.value) {
                return Ok(right);
            }
        }

        _ => {}
    }

    match bool_literal_value(&right) {
        Some(false) => {
            if is_known_bool_expression(&left.value) {
                return Ok(left);
            }
        }

        _ => {}
    }

    Ok(FirePositioned {
        position,
        value: FireExpression::Binary {
            left: Box::new(left),
            operator: FireBinaryOperator::NonShortCircuitOr,
            right: Box::new(right),
        },
    })
}

fn simplify_bool_equals(
    left: FirePositionedExpression,
    right: FirePositionedExpression,
    position: FirePosition,
    invert: bool,
) -> Result<FirePositionedExpression, FireError> {
    match bool_literal_value(&left) {
        Some(v) => {
            if is_known_bool_expression(&right.value) {
                if v {
                    if invert {
                        return Ok(not_expression(right, position));
                    }

                    return Ok(right);
                }

                if invert {
                    return Ok(right);
                }

                return Ok(not_expression(right, position));
            }
        }

        None => {}
    }

    match bool_literal_value(&right) {
        Some(v) => {
            if is_known_bool_expression(&left.value) {
                if v {
                    if invert {
                        return Ok(not_expression(left, position));
                    }

                    return Ok(left);
                }

                if invert {
                    return Ok(left);
                }

                return Ok(not_expression(left, position));
            }
        }

        None => {}
    }

    let operator = if invert {
        FireBinaryOperator::NotEquals
    } else {
        FireBinaryOperator::Equals
    };

    Ok(FirePositioned {
        position,
        value: FireExpression::Binary {
            left: Box::new(left),
            operator,
            right: Box::new(right),
        },
    })
}

fn bool_literal_value(expression: &FirePositionedExpression) -> Option<bool> {
    match &expression.value {
        FireExpression::Literal(literal) => match &literal.value {
            FireLiteral::Bool(v) => Some(*v),
            _ => None,
        },

        _ => None,
    }
}

fn bool_literal_expression(value: bool, position: FirePosition) -> FirePositionedExpression {
    FirePositioned {
        position: position.clone(),
        value: FireExpression::Literal(FirePositioned {
            position,
            value: FireLiteral::Bool(value),
        }),
    }
}

fn not_expression(
    expression: FirePositionedExpression,
    position: FirePosition,
) -> FirePositionedExpression {
    FirePositioned {
        position,
        value: FireExpression::Unary {
            operator: FireUnaryOperator::Not,
            value: Box::new(expression),
        },
    }
}

fn is_known_bool_expression(expression: &FireExpression) -> bool {
    match expression {
        FireExpression::Literal(literal) => match &literal.value {
            FireLiteral::Bool(_) => true,
            _ => false,
        },

        FireExpression::Unary {
            operator: FireUnaryOperator::Not,
            ..
        } => true,

        FireExpression::Binary { operator, .. } => match operator {
            FireBinaryOperator::ShortCircuitAnd
            | FireBinaryOperator::ShortCircuitOr
            | FireBinaryOperator::NonShortCircuitAnd
            | FireBinaryOperator::NonShortCircuitOr
            | FireBinaryOperator::Equals
            | FireBinaryOperator::NotEquals
            | FireBinaryOperator::GreaterThan
            | FireBinaryOperator::GreaterEqualsThan
            | FireBinaryOperator::LessThan
            | FireBinaryOperator::LessEqualsThan => true,

            _ => false,
        },

        _ => false,
    }
}

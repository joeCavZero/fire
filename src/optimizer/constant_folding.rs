use crate::core::*;
use crate::parser::*;

pub fn fold_expression(
    expression: FirePositionedExpression,
) -> Result<FirePositionedExpression, FireError> {
    let folded = match &expression.value {
        FireExpression::Unary { operator, value } => {
            let literal = match literal_from_expression(value) {
                Some(v) => v,
                None => return Ok(expression),
            };

            fold_unary(operator, literal)
        }

        FireExpression::Binary {
            left,
            operator,
            right,
        } => {
            let left_literal = match literal_from_expression(left) {
                Some(v) => v,
                None => return Ok(expression),
            };

            let right_literal = match literal_from_expression(right) {
                Some(v) => v,
                None => return Ok(expression),
            };

            fold_binary(operator, left_literal, right_literal)
        }

        _ => None,
    };

    match folded {
        Some(literal) => Ok(literal_expression(literal, expression.position)),
        None => Ok(expression),
    }
}

fn literal_from_expression(expression: &FirePositionedExpression) -> Option<&FireLiteral> {
    match &expression.value {
        FireExpression::Literal(literal) => Some(&literal.value),
        _ => None,
    }
}

fn literal_expression(literal: FireLiteral, position: FirePosition) -> FirePositionedExpression {
    FirePositioned {
        position: position.clone(),
        value: FireExpression::Literal(FirePositioned {
            position,
            value: literal,
        }),
    }
}

fn fold_unary(operator: &FireUnaryOperator, value: &FireLiteral) -> Option<FireLiteral> {
    match operator {
        FireUnaryOperator::Not => match value {
            FireLiteral::Bool(v) => Some(FireLiteral::Bool(!v)),
            _ => None,
        },

        FireUnaryOperator::Negate => match value {
            FireLiteral::Int(v) => match v.checked_neg() {
                Some(v) => Some(FireLiteral::Int(v)),
                None => None,
            },

            FireLiteral::Float32(v) => Some(FireLiteral::Float32(-v)),
            FireLiteral::Float64(v) => Some(FireLiteral::Float64(-v)),

            _ => None,
        },
    }
}

fn fold_binary(
    operator: &FireBinaryOperator,
    left: &FireLiteral,
    right: &FireLiteral,
) -> Option<FireLiteral> {
    match operator {
        FireBinaryOperator::Add => fold_add(left, right),
        FireBinaryOperator::Subtract => fold_subtract(left, right),
        FireBinaryOperator::Multiply => fold_multiply(left, right),
        FireBinaryOperator::Divide => fold_divide(left, right),
        FireBinaryOperator::Power => fold_power(left, right),
        FireBinaryOperator::Remainder => fold_remainder(left, right),

        FireBinaryOperator::Concat => fold_concat(left, right),

        FireBinaryOperator::ShortCircuitAnd | FireBinaryOperator::NonShortCircuitAnd => {
            fold_and(left, right)
        }

        FireBinaryOperator::ShortCircuitOr | FireBinaryOperator::NonShortCircuitOr => {
            fold_or(left, right)
        }

        FireBinaryOperator::Equals => fold_equals(left, right),
        FireBinaryOperator::NotEquals => fold_not_equals(left, right),

        FireBinaryOperator::GreaterThan => fold_greater_than(left, right),
        FireBinaryOperator::GreaterEqualsThan => fold_greater_equals_than(left, right),
        FireBinaryOperator::LessThan => fold_less_than(left, right),
        FireBinaryOperator::LessEqualsThan => fold_less_equals_than(left, right),

        FireBinaryOperator::As => None,
    }
}

fn fold_add(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => match a.checked_add(*b) {
            Some(v) => Some(FireLiteral::Int(v)),
            None => None,
        },

        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => match a.checked_add(*b) {
            Some(v) => Some(FireLiteral::Uint(v)),
            None => None,
        },

        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => match a.checked_add(*b) {
            Some(v) => Some(FireLiteral::Byte(v)),
            None => None,
        },

        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Float32(*a + *b)),

        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Float64(*a + *b)),

        _ => None,
    }
}

fn fold_subtract(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => match a.checked_sub(*b) {
            Some(v) => Some(FireLiteral::Int(v)),
            None => None,
        },

        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => match a.checked_sub(*b) {
            Some(v) => Some(FireLiteral::Uint(v)),
            None => None,
        },

        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => match a.checked_sub(*b) {
            Some(v) => Some(FireLiteral::Byte(v)),
            None => None,
        },

        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Float32(*a - *b)),

        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Float64(*a - *b)),

        _ => None,
    }
}

fn fold_multiply(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => match a.checked_mul(*b) {
            Some(v) => Some(FireLiteral::Int(v)),
            None => None,
        },

        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => match a.checked_mul(*b) {
            Some(v) => Some(FireLiteral::Uint(v)),
            None => None,
        },

        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => match a.checked_mul(*b) {
            Some(v) => Some(FireLiteral::Byte(v)),
            None => None,
        },

        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Float32(*a * *b)),

        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Float64(*a * *b)),

        _ => None,
    }
}

fn fold_divide(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(_), FireLiteral::Int(0)) => None,
        (FireLiteral::Uint(_), FireLiteral::Uint(0)) => None,
        (FireLiteral::Byte(_), FireLiteral::Byte(0)) => None,
        (FireLiteral::Float32(_), FireLiteral::Float32(v)) if *v == 0.0 => None,
        (FireLiteral::Float64(_), FireLiteral::Float64(v)) if *v == 0.0 => None,

        (FireLiteral::Int(a), FireLiteral::Int(b)) => match a.checked_div(*b) {
            Some(v) => Some(FireLiteral::Int(v)),
            None => None,
        },

        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => match a.checked_div(*b) {
            Some(v) => Some(FireLiteral::Uint(v)),
            None => None,
        },

        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => match a.checked_div(*b) {
            Some(v) => Some(FireLiteral::Byte(v)),
            None => None,
        },

        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Float32(*a / *b)),

        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Float64(*a / *b)),

        _ => None,
    }
}

fn fold_remainder(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(_), FireLiteral::Int(0)) => None,
        (FireLiteral::Uint(_), FireLiteral::Uint(0)) => None,
        (FireLiteral::Byte(_), FireLiteral::Byte(0)) => None,
        (FireLiteral::Float32(_), FireLiteral::Float32(v)) if *v == 0.0 => None,
        (FireLiteral::Float64(_), FireLiteral::Float64(v)) if *v == 0.0 => None,

        (FireLiteral::Int(a), FireLiteral::Int(b)) => match a.checked_rem(*b) {
            Some(v) => Some(FireLiteral::Int(v)),
            None => None,
        },

        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => match a.checked_rem(*b) {
            Some(v) => Some(FireLiteral::Uint(v)),
            None => None,
        },

        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => match a.checked_rem(*b) {
            Some(v) => Some(FireLiteral::Byte(v)),
            None => None,
        },

        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Float32(*a % *b)),

        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Float64(*a % *b)),

        _ => None,
    }
}

fn fold_power(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => {
            let exp = match u32::try_from(*b) {
                Ok(v) => v,
                Err(_) => return None,
            };

            match a.checked_pow(exp) {
                Some(v) => Some(FireLiteral::Int(v)),
                None => None,
            }
        }

        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => {
            let exp = match u32::try_from(*b) {
                Ok(v) => v,
                Err(_) => return None,
            };

            match a.checked_pow(exp) {
                Some(v) => Some(FireLiteral::Uint(v)),
                None => None,
            }
        }

        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => {
            let exp = u32::from(*b);

            match a.checked_pow(exp) {
                Some(v) => Some(FireLiteral::Byte(v)),
                None => None,
            }
        }

        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => {
            Some(FireLiteral::Float32(a.powf(*b)))
        }

        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => {
            Some(FireLiteral::Float64(a.powf(*b)))
        }

        _ => None,
    }
}

fn fold_concat(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::String(a), FireLiteral::String(b)) => {
            let mut value = String::new();
            value.push_str(a);
            value.push_str(b);

            Some(FireLiteral::String(value))
        }

        _ => None,
    }
}

fn fold_and(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Bool(a), FireLiteral::Bool(b)) => Some(FireLiteral::Bool(*a && *b)),

        _ => None,
    }
}

fn fold_or(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Bool(a), FireLiteral::Bool(b)) => Some(FireLiteral::Bool(*a || *b)),

        _ => None,
    }
}

fn fold_equals(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Nil, FireLiteral::Nil) => Some(FireLiteral::Bool(true)),

        (FireLiteral::Int(a), FireLiteral::Int(b)) => Some(FireLiteral::Bool(*a == *b)),
        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => Some(FireLiteral::Bool(*a == *b)),
        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => Some(FireLiteral::Bool(*a == *b)),

        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Bool(*a == *b)),
        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Bool(*a == *b)),

        (FireLiteral::Bool(a), FireLiteral::Bool(b)) => Some(FireLiteral::Bool(*a == *b)),

        (FireLiteral::String(a), FireLiteral::String(b)) => Some(FireLiteral::Bool(a == b)),

        _ => None,
    }
}

fn fold_not_equals(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match fold_equals(left, right) {
        Some(FireLiteral::Bool(v)) => Some(FireLiteral::Bool(!v)),
        _ => None,
    }
}

fn fold_greater_than(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => Some(FireLiteral::Bool(*a > *b)),
        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => Some(FireLiteral::Bool(*a > *b)),
        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => Some(FireLiteral::Bool(*a > *b)),
        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Bool(*a > *b)),
        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Bool(*a > *b)),
        _ => None,
    }
}

fn fold_greater_equals_than(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => Some(FireLiteral::Bool(*a >= *b)),
        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => Some(FireLiteral::Bool(*a >= *b)),
        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => Some(FireLiteral::Bool(*a >= *b)),
        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Bool(*a >= *b)),
        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Bool(*a >= *b)),
        _ => None,
    }
}

fn fold_less_than(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => Some(FireLiteral::Bool(*a < *b)),
        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => Some(FireLiteral::Bool(*a < *b)),
        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => Some(FireLiteral::Bool(*a < *b)),
        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Bool(*a < *b)),
        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Bool(*a < *b)),
        _ => None,
    }
}

fn fold_less_equals_than(left: &FireLiteral, right: &FireLiteral) -> Option<FireLiteral> {
    match (left, right) {
        (FireLiteral::Int(a), FireLiteral::Int(b)) => Some(FireLiteral::Bool(*a <= *b)),
        (FireLiteral::Uint(a), FireLiteral::Uint(b)) => Some(FireLiteral::Bool(*a <= *b)),
        (FireLiteral::Byte(a), FireLiteral::Byte(b)) => Some(FireLiteral::Bool(*a <= *b)),
        (FireLiteral::Float32(a), FireLiteral::Float32(b)) => Some(FireLiteral::Bool(*a <= *b)),
        (FireLiteral::Float64(a), FireLiteral::Float64(b)) => Some(FireLiteral::Bool(*a <= *b)),
        _ => None,
    }
}

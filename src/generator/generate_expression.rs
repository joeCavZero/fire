use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub fn generate_expression(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    expression: &FirePositionedExpression,
) -> Result<(), FireError> {
    match &expression.value {
        FireExpression::Literal(literal) => generate_literal(env, context, literal),
        FireExpression::Identifier(identifier) => generate_identifier(env, context, identifier),
        FireExpression::Unary { operator, value } => {
            match generate_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_expression".to_string(),
                    )));
                }
            }

            match operator {
                FireUnaryOperator::Negate => {
                    context.push_positioned_instruction(
                        FireInstruction::Negate,
                        expression.position.clone(),
                    );
                }
                FireUnaryOperator::Not => {
                    context.push_positioned_instruction(
                        FireInstruction::Not,
                        expression.position.clone(),
                    );
                }
            }

            Ok(())
        }
        FireExpression::Binary {
            left,
            operator,
            right,
        } => {
            match generate_expression(env, context, left) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_expression".to_string(),
                    )));
                }
            }

            match operator {
                FireBinaryOperator::ShortCircuitAnd | FireBinaryOperator::ShortCircuitOr => {
                    context.push_positioned_instruction(
                        FireInstruction::Duplicate,
                        expression.position.clone(),
                    );
                    let jump_index = context.bytecode.len();
                    context.push_positioned_instruction(
                        match operator {
                            FireBinaryOperator::ShortCircuitAnd => {
                                FireInstruction::JumpIfFalse(usize::MAX)
                            }
                            FireBinaryOperator::ShortCircuitOr => {
                                FireInstruction::JumpIfTrue(usize::MAX)
                            }
                            _ => unreachable!(),
                        },
                        expression.position.clone(),
                    );
                    context.push_positioned_instruction(
                        FireInstruction::Pop,
                        expression.position.clone(),
                    );

                    match generate_expression(env, context, right) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating generate_expression".to_string(),
                            )));
                        }
                    };

                    let target = context.bytecode.len();
                    context.patch_jump(jump_index, target);
                }
                _ => {
                    match generate_expression(env, context, right) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating generate_expression".to_string(),
                            )));
                        }
                    };
                    generate_binary_operator(context, operator, expression.position.clone());
                }
            }

            Ok(())
        }
        FireExpression::ComparisonChain {
            operands,
            operators,
        } => generate_comparison_chain(
            env,
            context,
            operands,
            operators,
            expression.position.clone(),
        ),
        FireExpression::Type(type_expression) => {
            generate_type_expression(env, context, type_expression)
        }
        FireExpression::FuncCall(call) => {
            generate_function_call(env, context, call, expression.position.clone())
        }
        FireExpression::MethodCall(call) => {
            generate_method_call(env, context, call, expression.position.clone())
        }
        FireExpression::AttributeAccess(attribute) => {
            match generate_expression(env, context, &attribute.object) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_expression".to_string(),
                    )));
                }
            };
            let name = env.ensure_pooled_name_ptr(attribute.name.value.clone());
            context.push_positioned_instruction(
                FireInstruction::GetAttribute(name),
                expression.position.clone(),
            );
            Ok(())
        }
        FireExpression::MemberAccess(member) => {
            match generate_expression(env, context, &member.object) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_expression".to_string(),
                    )));
                }
            };
            let name = env.ensure_pooled_name_ptr(member.name.value.clone());
            context.push_positioned_instruction(
                FireInstruction::GetMember(name),
                expression.position.clone(),
            );
            Ok(())
        }
        FireExpression::Index(index) => {
            generate_index_expression(env, context, index, expression.position.clone())
        }
        FireExpression::ObjectConstruction(construction) => {
            generate_object_construction(env, context, construction, expression.position.clone())
        }
        FireExpression::OperationCall {
            left,
            operation,
            right,
        } => generate_operation_call(
            env,
            context,
            left,
            operation,
            right,
            expression.position.clone(),
        ),
        FireExpression::Try { value, elsing } => generate_try_expression(
            env,
            context,
            value,
            elsing.as_deref(),
            expression.position.clone(),
        ),
    }
}

/// `o0 op1 o1 op2 o2 ...` as `(o0 op1 o1) & (o1 op2 o2) & ...`. Every operand
/// is evaluated once, left to right; inner operands are kept in temporaries
/// because each one is the right side of one comparison and the left side of
/// the next. Every comparison runs (`&` does not short-circuit).
pub fn generate_comparison_chain(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    operands: &Vec<FirePositionedExpression>,
    operators: &Vec<FireBinaryOperator>,
    pos: FirePosition,
) -> Result<(), FireError> {
    if operands.len() != operators.len() + 1 || operators.is_empty() {
        return Err(FireError::new_positioned_message(
            "malformed comparison chain".to_string(),
            pos,
        ));
    }

    let mut previous: Option<usize> = None;

    for (index, operand) in operands.iter().enumerate() {
        if let Some(local) = previous {
            context.push_positioned_instruction(FireInstruction::PushLocal(local), pos.clone());
        }

        let is_inner = index > 0 && index + 1 < operands.len();
        let temporary = if is_inner {
            Some(generate_reserved_temporary_local(env, context, pos.clone()))
        } else {
            None
        };

        match generate_expression(env, context, operand) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating comparison chain".to_string(),
                )));
            }
        }

        if let Some(local) = temporary {
            context.push_positioned_instruction(FireInstruction::StoreLocal(local), pos.clone());
            context.push_positioned_instruction(FireInstruction::PushLocal(local), pos.clone());
        }

        if index == 0 {
            continue;
        }

        generate_binary_operator(context, &operators[index - 1], operand.position.clone());

        if index > 1 {
            context.push_positioned_instruction(FireInstruction::And, pos.clone());
        }

        previous = temporary;
    }

    Ok(())
}

pub fn generate_method_call(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    call: &FireMethodCallExpression,
    pos: FirePosition,
) -> Result<(), FireError> {
    let object_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &call.object) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating method call object".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::StoreLocal(object_local), pos.clone());

    let method = env.ensure_pooled_name_ptr(call.method.value.clone());

    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::GetAttribute(method), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());

    for arg in &call.args {
        match generate_expression(env, context, &arg.value.expression) {
            Ok(()) => {}

            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating method call arg".to_string(),
                )));
            }
        }
    }

    context.push_positioned_instruction(FireInstruction::FunctionCall(call.args.len() + 1), pos);

    Ok(())
}

pub fn generate_object_construction(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    construction: &FireObjectConstructionExpression,
    pos: FirePosition,
) -> Result<(), FireError> {
    match generate_expression(env, context, &construction.object_type) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_expression".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::CreateTypedObject, pos.clone());

    for field in &construction.fields {
        context
            .push_positioned_instruction(FireInstruction::Duplicate, field.name.position.clone());

        let name = env.ensure_pooled_name_ptr(field.name.value.clone());

        match generate_expression(env, context, &field.value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_expression".to_string(),
                )));
            }
        }

        context.push_positioned_instruction(
            FireInstruction::SetAttribute(name),
            field.name.position.clone(),
        );
    }

    Ok(())
}

pub fn generate_try_expression(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    value: &FirePositionedExpression,
    elsing: Option<&FirePositionedExpression>,
    pos: FirePosition,
) -> Result<(), FireError> {
    match &value.value {
        FireExpression::FuncCall(call) => {
            match generate_expression(env, context, &call.function) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating try function call".to_string(),
                    )));
                }
            }

            let variadic_index = match generate_function_call_args(env, context, &call.args) {
                Ok(value) => value,
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating try function call args".to_string(),
                    )));
                }
            };

            match variadic_index {
                Some(index) => {
                    context.push_positioned_instruction(
                        FireInstruction::TryFunctionCallSpread(index),
                        pos.clone(),
                    );
                }

                None => {
                    context.push_positioned_instruction(
                        FireInstruction::TryFunctionCall(call.args.len()),
                        pos.clone(),
                    );
                }
            }
        }

        FireExpression::MethodCall(call) => {
            let object_local = generate_reserved_temporary_local(env, context, pos.clone());

            match generate_expression(env, context, &call.object) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating try method call object".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(
                FireInstruction::StoreLocal(object_local),
                pos.clone(),
            );

            let method = env.ensure_pooled_name_ptr(call.method.value.clone());

            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
            context.push_positioned_instruction(FireInstruction::GetAttribute(method), pos.clone());
            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());

            let variadic_index = match generate_function_call_args(env, context, &call.args) {
                Ok(value) => value,
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating try method call args".to_string(),
                    )));
                }
            };

            match variadic_index {
                Some(index) => {
                    context.push_positioned_instruction(
                        FireInstruction::TryFunctionCallSpread(index + 1),
                        pos.clone(),
                    );
                }

                None => {
                    context.push_positioned_instruction(
                        FireInstruction::TryFunctionCall(call.args.len() + 1),
                        pos.clone(),
                    );
                }
            }
        }

        FireExpression::OperationCall {
            left,
            operation,
            right,
        } => {
            match generate_expression(env, context, operation) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating try operation call operation".to_string(),
                    )));
                }
            }

            match generate_expression(env, context, left) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating try operation call left".to_string(),
                    )));
                }
            }

            match generate_expression(env, context, right) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating try operation call right".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(FireInstruction::TryOperationCall, pos.clone());
        }

        _ => {
            return Err(FireError::new_positioned_message(
                "expected function, method or operation call after try".to_string(),
                value.position.clone(),
            ));
        }
    }

    let success_jump = context.bytecode.len();

    context.push_positioned_instruction(FireInstruction::JumpIfTrue(usize::MAX), pos.clone());
    context.push_positioned_instruction(FireInstruction::Pop, pos.clone());

    match elsing {
        Some(elsing) => match generate_expression(env, context, elsing) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating try else expression".to_string(),
                )));
            }
        },

        None => {
            context.push_const_and_const_instruction(env, FireValue::Cell(FireCell::Nil), pos);
        }
    }

    let end = context.bytecode.len();
    context.patch_jump(success_jump, end);

    Ok(())
}

pub fn generate_index_expression(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    index: &FireIndexExpression,
    pos: FirePosition,
) -> Result<(), FireError> {
    match generate_expression(env, context, &index.object) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_expression".to_string(),
            )));
        }
    }

    match generate_expression(env, context, &index.index) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_expression".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::GetIndex, pos);
    Ok(())
}

pub fn generate_type_expression(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    type_expression: &FirePositionedTypeExpression,
) -> Result<(), FireError> {
    match &type_expression.value {
        FireTypeExpression::Custom(expression) => generate_expression(env, context, expression),

        // `T[]`: a constant when `T` is known statically (`int[]`, `int[][]`),
        // otherwise `T` is evaluated and checked to be a type at runtime.
        FireTypeExpression::Vector(inner) => match static_type_from_expression(type_expression) {
            Some(vector_type) => {
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(FireBox::Type(vector_type)),
                    type_expression.position.clone(),
                );

                Ok(())
            }

            None => {
                match generate_type_expression(env, context, inner) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating vector type".to_string(),
                        )));
                    }
                }

                context.push_positioned_instruction(
                    FireInstruction::CreateVectorType,
                    type_expression.position.clone(),
                );

                Ok(())
            }
        },

        // `map(K, V)`: a constant when K and V are known statically, otherwise
        // both are evaluated and checked to be types at runtime.
        FireTypeExpression::Map(key, value) => match static_type_from_expression(type_expression) {
            Some(map_type) => {
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(FireBox::Type(map_type)),
                    type_expression.position.clone(),
                );

                Ok(())
            }

            None => {
                for part in [key, value] {
                    match generate_type_expression(env, context, part) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating map type".to_string(),
                            )));
                        }
                    }
                }

                context.push_positioned_instruction(
                    FireInstruction::CreateMapType,
                    type_expression.position.clone(),
                );

                Ok(())
            }
        },

        FireTypeExpression::TypeLiteral(literal) => {
            generate_type_literal(env, context, literal, type_expression.position.clone())
        }

        _ => {
            let typ = match static_type_from_expression(type_expression) {
                Some(typ) => typ,
                None => {
                    return Err(FireError::new_positioned_message(
                        "expected type value".to_string(),
                        type_expression.position.clone(),
                    ));
                }
            };

            context.push_const_and_const_instruction(
                env,
                FireValue::Box(FireBox::Type(typ)),
                type_expression.position.clone(),
            );

            Ok(())
        }
    }
}

pub fn static_type_from_expression(
    type_expression: &FirePositionedTypeExpression,
) -> Option<FireType> {
    match &type_expression.value {
        FireTypeExpression::Nil => Some(FireType::Nil),
        FireTypeExpression::Int => Some(FireType::Int),
        FireTypeExpression::Uint => Some(FireType::Uint),
        FireTypeExpression::Float32 => Some(FireType::Float32),
        FireTypeExpression::Float64 => Some(FireType::Float64),
        FireTypeExpression::Byte => Some(FireType::Byte),
        FireTypeExpression::Bool => Some(FireType::Bool),
        FireTypeExpression::String => Some(FireType::String),
        FireTypeExpression::Object => Some(FireType::Object),
        FireTypeExpression::Type => Some(FireType::Type),
        FireTypeExpression::Module => Some(FireType::Module),
        FireTypeExpression::Function => Some(FireType::Function),
        FireTypeExpression::Operation => Some(FireType::Operator),
        FireTypeExpression::Thread => Some(FireType::Thread),
        FireTypeExpression::Any => Some(FireType::Any),
        FireTypeExpression::Vector(inner) => match static_type_from_expression(inner) {
            Some(inner_type) => Some(FireType::Vector(Box::new(inner_type))),
            None => None,
        },
        FireTypeExpression::Map(key, value) => {
            match (
                static_type_from_expression(key),
                static_type_from_expression(value),
            ) {
                (Some(key), Some(value)) => Some(FireType::Map(Box::new(key), Box::new(value))),
                _ => None,
            }
        }
        FireTypeExpression::TypeLiteral(_) => Some(FireType::Type),
        FireTypeExpression::Custom(_) => None,
    }
}

use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub fn generate_literal(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    literal: &FirePositionedLiteral,
) -> Result<(), FireError> {
    match &literal.value {
        FireLiteral::Type(type_literal) => {
            return generate_type_literal(env, context, type_literal, literal.position.clone());
        }
        FireLiteral::Module(module) => {
            return generate_module_literal(env, context, module, literal.position.clone());
        }
        FireLiteral::Vector(values) => {
            return generate_vector_literal(env, context, values, literal.position.clone());
        }
        FireLiteral::Object(fields) => {
            return generate_object_literal(env, context, fields, literal.position.clone());
        }
        _ => {}
    }

    let value = match &literal.value {
        FireLiteral::Nil => FireValue::Cell(FireCell::Nil),
        FireLiteral::Int(value) => FireValue::Cell(FireCell::Int(*value)),
        FireLiteral::Uint(value) => FireValue::Cell(FireCell::Uint(*value)),
        FireLiteral::Byte(value) => FireValue::Cell(FireCell::Byte(*value)),
        FireLiteral::Float32(value) => FireValue::Cell(FireCell::Float32(*value)),
        FireLiteral::Float64(value) => FireValue::Cell(FireCell::Float64(*value)),
        FireLiteral::Bool(value) => FireValue::Cell(FireCell::Bool(*value)),
        FireLiteral::String(value) => FireValue::Box(FireBox::String(value.clone())),
        FireLiteral::Type(_) => unreachable!(),
        FireLiteral::Function(function) => {
            match generate_function_value(
                env,
                context,
                &function.params,
                &function.body,
                literal.position.clone(),
            ) {
                Ok(value) => FireValue::Box(value),
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_literal".to_string(),
                    )));
                }
            }
        }
        FireLiteral::Module(_) => unreachable!(),
        FireLiteral::Vector(_) => unreachable!(),
        FireLiteral::Operation(operation) => {
            match generate_operation_value(
                env,
                context,
                &operation.params,
                &operation.body,
                literal.position.clone(),
            ) {
                Ok(value) => FireValue::Box(value),
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_literal".to_string(),
                    )));
                }
            }
        }
        FireLiteral::Object(_) => unreachable!(),
    };

    context.push_const_and_const_instruction(env, value, literal.position.clone());
    Ok(())
}

pub fn generate_type_literal(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    literal: &FireTypeLiteral,
    pos: FirePosition,
) -> Result<(), FireError> {
    match generate_type_literal_after_base(env, context, literal, pos) {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn generate_object_literal(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    fields: &[FireObjectFieldLiteral],
    pos: FirePosition,
) -> Result<(), FireError> {
    context.push_positioned_instruction(FireInstruction::CreateEmptyObject, pos);

    for field in fields {
        context
            .push_positioned_instruction(FireInstruction::Duplicate, field.name.position.clone());

        let name = env.ensure_pooled_name_ptr(field.name.value.clone());

        match generate_expression(env, context, &field.value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_literal".to_string(),
                )));
            }
        };
        context.push_positioned_instruction(
            FireInstruction::SetAttribute(name),
            field.name.position.clone(),
        );
    }

    Ok(())
}

pub fn generate_type_literal_after_base(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    literal: &FireTypeLiteral,
    pos: FirePosition,
) -> Result<(), FireError> {
    for super_type in &literal.supers {
        match generate_expression(env, context, super_type) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_literal".to_string(),
                )));
            }
        }
    }

    context
        .push_positioned_instruction(FireInstruction::CreateSuperType(literal.supers.len()), pos);

    for binded_field in &literal.fields {
        let (field, immutable) = match binded_field {
            FireBinded::Mutable(field) => (field, false),
            FireBinded::Immutable(field) => (field, true),
        };
        context.push_positioned_instruction(FireInstruction::Duplicate, field.position.clone());

        let name = env.ensure_pooled_name_ptr(field.value.name.value.clone());

        match &field.value.value {
            Some(value) => match generate_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_literal".to_string(),
                    )));
                }
            },
            None => context.push_const_and_const_instruction(
                env,
                FireValue::Cell(FireCell::Nil),
                field.position.clone(),
            ),
        }

        generate_make_immutable_if_needed(context, immutable, field.position.clone());
        context.push_positioned_instruction(
            FireInstruction::SetAttribute(name),
            field.position.clone(),
        );
    }

    for binded_function in &literal.functions {
        let (function, immutable) = match binded_function {
            FireBinded::Mutable(function) => (function, false),
            FireBinded::Immutable(function) => (function, true),
        };
        context.push_positioned_instruction(FireInstruction::Duplicate, function.position.clone());

        let name = env.ensure_pooled_name_ptr(function.value.name.value.clone());

        let value = match generate_function_declaration_value(env, context, function) {
            Ok(value) => value,
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_literal".to_string(),
                )));
            }
        };

        context.push_const_and_const_instruction(
            env,
            FireValue::Box(value),
            function.position.clone(),
        );

        generate_make_immutable_if_needed(context, immutable, function.position.clone());
        context.push_positioned_instruction(
            FireInstruction::SetAttribute(name),
            function.position.clone(),
        );
    }

    Ok(())
}

pub fn generate_vector_literal(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    values: &[FirePositionedExpression],
    pos: FirePosition,
) -> Result<(), FireError> {
    for value in values {
        match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_literal".to_string(),
                )));
            }
        };
    }

    context.push_positioned_instruction(FireInstruction::CreateVector(values.len()), pos);

    Ok(())
}

pub fn generate_module_literal(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    module: &FireModuleLiteral,
    pos: FirePosition,
) -> Result<(), FireError> {
    context.push_positioned_instruction(FireInstruction::CreateEmptyModule, pos);

    for binded_declaration in &module.body {
        let declaration = match binded_declaration {
            FireBinded::Mutable(declaration) | FireBinded::Immutable(declaration) => declaration,
        };

        let name = match declaration {
            FireDeclaration::Var(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::As(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Function(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Type(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Module(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Operation(declaration) => declaration.value.name.value.clone(),
        };

        let name_ptr = env.ensure_pooled_name_ptr(name);

        let member_pos = declaration_position(declaration);
        context.push_positioned_instruction(FireInstruction::Duplicate, member_pos.clone());

        match declaration {
            FireDeclaration::Var(declaration) => match &declaration.value.value {
                Some(value) => match generate_expression(env, context, value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_literal".to_string(),
                        )));
                    }
                },
                None => context.push_const_and_const_instruction(
                    env,
                    FireValue::Cell(FireCell::Nil),
                    member_pos.clone(),
                ),
            },

            FireDeclaration::As(declaration) => {
                match generate_expression(env, context, &declaration.value.value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_literal".to_string(),
                        )));
                    }
                };
            }

            FireDeclaration::Function(declaration) => {
                let value = match generate_function_declaration_value(env, context, declaration) {
                    Ok(v) => v,
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_literal".to_string(),
                        )));
                    }
                };
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(value),
                    member_pos.clone(),
                );
            }

            FireDeclaration::Type(declaration) => match &declaration.value.value {
                Some(value) => match generate_type_expression(env, context, value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_literal".to_string(),
                        )));
                    }
                },
                None => {
                    let literal = FireTypeLiteral {
                        supers: declaration.value.supers.clone(),
                        fields: declaration.value.fields.clone(),
                        functions: declaration.value.functions.clone(),
                    };

                    match generate_type_literal(env, context, &literal, member_pos.clone()) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating generate_literal".to_string(),
                            )));
                        }
                    };
                }
            },

            FireDeclaration::Module(declaration) => {
                match generate_module_declaration_value(env, context, declaration) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_literal".to_string(),
                        )));
                    }
                };
            }

            FireDeclaration::Operation(declaration) => {
                let value = match generate_operation_declaration_value(env, context, declaration) {
                    Ok(v) => v,
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_literal".to_string(),
                        )));
                    }
                };
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(value),
                    member_pos.clone(),
                );
            }
        }

        context.push_positioned_instruction(FireInstruction::SetMember(name_ptr), member_pos);
    }

    Ok(())
}

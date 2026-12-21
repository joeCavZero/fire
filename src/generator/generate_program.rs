use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub fn generate_program(
    env: &mut FireEnv,
    declarations: &Vec<FireBindedDeclaration>,
) -> Result<FireUnit, FireError> {
    let using_unit = FireUnit::library();

    generate_program_using(env, declarations, &using_unit)
}

pub fn generate_program_using(
    env: &mut FireEnv,
    declarations: &Vec<FireBindedDeclaration>,
    using_unit: &FireUnit,
) -> Result<FireUnit, FireError> {
    let mut context = FireGeneratorContext::new();
    context.use_globals(env, using_unit.globals().clone());

    match allocate_program_globals(env, declarations, &mut context) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_program".to_string(),
            )));
        }
    }

    match generate_program_initialization(env, declarations, &mut context) {
        Ok(()) => {}
        Err(e) => return Err(e),
    };

    let globals = context.globals().clone();

    let terminal_pos = match declarations.last() {
        Some(declaration) => match declaration {
            FireBinded::Mutable(declaration) | FireBinded::Immutable(declaration) => {
                declaration_position(declaration)
            }
        },
        // An empty program has no source node to associate with its synthetic return.
        None => FirePosition::new(0, 0, None),
    };
    let program_init = create_anonymous_bytecode_function(
        env,
        context,
        FireBytecodeFunctionParams::Fixed(0),
        terminal_pos,
    );

    Ok(FireUnit::new(
        program_init,
        globals,
        using_unit.custom_access().clone(),
        using_unit.custom_call().cloned(),
        using_unit.custom_add().cloned(),
        using_unit.custom_subtract().cloned(),
        using_unit.custom_multiply().cloned(),
        using_unit.custom_divide().cloned(),
        using_unit.custom_power().cloned(),
        using_unit.custom_remainder().cloned(),
        using_unit.custom_negate().cloned(),
        using_unit.custom_concat().cloned(),
        using_unit.custom_and().cloned(),
        using_unit.custom_or().cloned(),
        using_unit.custom_not().cloned(),
        using_unit.custom_equals().cloned(),
        using_unit.custom_not_equals().cloned(),
        using_unit.custom_greater_than().cloned(),
        using_unit.custom_greater_equals_than().cloned(),
        using_unit.custom_less_than().cloned(),
        using_unit.custom_less_equals_than().cloned(),
    ))
}

fn allocate_program_globals(
    env: &mut FireEnv,
    declarations: &Vec<FireBindedDeclaration>,
    context: &mut FireGeneratorContext,
) -> Result<(), FireError> {
    for declaration in declarations {
        let name = declaration_name(declaration);
        let name_ptr = env.ensure_pooled_name_ptr(name);

        let heap_ptr = env.create_heap_value(FireValue::Cell(FireCell::Nil));

        let value = match declaration {
            FireBinded::Mutable(_) => FireBinded::Mutable(heap_ptr),

            FireBinded::Immutable(_) => FireBinded::Immutable(heap_ptr),
        };

        context.insert_global(name_ptr, value);
    }

    Ok(())
}

pub fn get_allocated_global(
    env: &mut FireEnv,
    context: &FireGeneratorContext,
    name: &str,
) -> Option<FireBindedHeapPtr> {
    let name_ptr = env.ensure_pooled_name_ptr(name.to_string());

    match context.get_global(name_ptr) {
        Some(value) => Some(value.clone()),
        None => None,
    }
}

fn declaration_name(declaration: &FireBindedDeclaration) -> String {
    let declaration = match declaration {
        FireBinded::Mutable(declaration) => declaration,
        FireBinded::Immutable(declaration) => declaration,
    };

    match declaration {
        FireDeclaration::Var(declaration) => declaration.value.name.value.clone(),
        FireDeclaration::As(declaration) => declaration.value.name.value.clone(),
        FireDeclaration::Function(declaration) => declaration.value.name.value.clone(),
        FireDeclaration::Type(declaration) => declaration.value.name.value.clone(),
        FireDeclaration::Module(declaration) => declaration.value.name.value.clone(),
        FireDeclaration::Operation(declaration) => declaration.value.name.value.clone(),
    }
}

fn generate_program_initialization(
    env: &mut FireEnv,
    declarations: &Vec<FireBindedDeclaration>,
    context: &mut FireGeneratorContext,
) -> Result<(), FireError> {
    for declaration in declarations {
        let declaration = match declaration {
            FireBinded::Mutable(declaration) => declaration,
            FireBinded::Immutable(declaration) => declaration,
        };

        match declaration {
            FireDeclaration::Var(variable) => {
                match generate_global_variable(env, context, variable) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating global variable".to_string(),
                        )));
                    }
                }
            }
            FireDeclaration::Function(function) => {
                match generate_global_function(env, context, function) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_program".to_string(),
                        )));
                    }
                }
            }

            FireDeclaration::Operation(operation) => {
                match generate_global_operation(env, context, operation) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_program".to_string(),
                        )));
                    }
                }
            }

            FireDeclaration::Type(declaration) => {
                match generate_global_type(env, context, declaration) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_program".to_string(),
                        )));
                    }
                }
            }
            FireDeclaration::Module(module) => match generate_global_module(env, context, module) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_program".to_string(),
                    )));
                }
            },
            FireDeclaration::As(declaration) => {
                match generate_global_as(env, context, declaration) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating global as".to_string(),
                        )));
                    }
                }
            }
        }
    }

    Ok(())
}

fn generate_global_variable(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    declaration: &FirePositionedVariableDeclaration,
) -> Result<(), FireError> {
    let value_ptr = match get_allocated_global(env, context, &declaration.value.name.value) {
        Some(value) => *value.value(),
        None => {
            return Err(FireError::new_positioned_message(
                "global variable was not allocated".to_string(),
                declaration.value.name.position.clone(),
            ));
        }
    };

    context.push_positioned_instruction(
        FireInstruction::PushHeapRef(value_ptr),
        declaration.position.clone(),
    );

    match &declaration.value.value {
        Some(value) => match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => return Err(e),
        },

        None => {
            context.push_const_and_const_instruction(
                env,
                FireValue::Cell(FireCell::Nil),
                declaration.position.clone(),
            );
        }
    }

    context.push_positioned_instruction(FireInstruction::StoreHeap, declaration.position.clone());

    Ok(())
}

fn generate_global_operation(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedOperationDeclaration,
) -> Result<(), FireError> {
    let value_ptr = match get_allocated_global(env, context, &declaration.value.name.value) {
        Some(value) => *value.value(),
        None => {
            return Err(FireError::new_positioned_message(
                "global operation was not allocated".to_string(),
                declaration.value.name.position.clone(),
            ));
        }
    };

    let value = match generate_operation_declaration_value(env, context, declaration) {
        Ok(value) => value,
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_program".to_string(),
            )));
        }
    };

    context.push_positioned_instruction(
        FireInstruction::PushHeapRef(value_ptr),
        declaration.position.clone(),
    );
    context.push_const_and_const_instruction(
        env,
        FireValue::Box(value),
        declaration.position.clone(),
    );
    context.push_positioned_instruction(FireInstruction::StoreHeap, declaration.position.clone());

    Ok(())
}

fn generate_global_function(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedFunctionDeclaration,
) -> Result<(), FireError> {
    let value_ptr = match get_allocated_global(env, context, &declaration.value.name.value) {
        Some(value) => *value.value(),
        None => {
            return Err(FireError::new_positioned_message(
                "global function was not allocated".to_string(),
                declaration.value.name.position.clone(),
            ));
        }
    };

    let value = match generate_function_declaration_value(env, context, declaration) {
        Ok(value) => value,
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_program".to_string(),
            )));
        }
    };

    context.push_positioned_instruction(
        FireInstruction::PushHeapRef(value_ptr),
        declaration.position.clone(),
    );
    context.push_const_and_const_instruction(
        env,
        FireValue::Box(value),
        declaration.position.clone(),
    );
    context.push_positioned_instruction(FireInstruction::StoreHeap, declaration.position.clone());

    Ok(())
}

fn generate_global_module(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    declaration: &FirePositionedModuleDeclaration,
) -> Result<(), FireError> {
    let module_ptr = match get_allocated_global(env, context, &declaration.value.name.value) {
        Some(value) => *value.value(),
        None => {
            return Err(FireError::new_positioned_message(
                "global module was not allocated".to_string(),
                declaration.value.name.position.clone(),
            ));
        }
    };

    context.push_positioned_instruction(
        FireInstruction::PushHeapRef(module_ptr),
        declaration.position.clone(),
    );
    context.push_positioned_instruction(
        FireInstruction::CreateEmptyModule,
        declaration.position.clone(),
    );
    context.push_positioned_instruction(FireInstruction::StoreHeap, declaration.position.clone());

    match generate_module_members_into_existing_module(
        env,
        context,
        module_ptr,
        &declaration.value.body,
    ) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating global module members".to_string(),
            )));
        }
    }

    Ok(())
}

fn generate_module_members_into_existing_module(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    module_ptr: FireHeapPtr,
    body: &Vec<FireBindedDeclaration>,
) -> Result<(), FireError> {
    context.push_scope();

    let result = generate_module_members_into_existing_module_scope(env, context, module_ptr, body);

    context.pop_scope();

    match result {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

fn generate_module_members_into_existing_module_scope(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    module_ptr: FireHeapPtr,
    body: &Vec<FireBindedDeclaration>,
) -> Result<(), FireError> {
    for binded_declaration in body {
        let (declaration, immutable) = match binded_declaration {
            FireBinded::Mutable(declaration) => (declaration, false),
            FireBinded::Immutable(declaration) => (declaration, true),
        };
        let pos = declaration_position(declaration);
        let local = generate_reserved_temporary_local(env, context, pos.clone());

        let name = declaration_name(binded_declaration);
        let name_ptr = env.ensure_pooled_name_ptr(name.clone());

        context.push_positioned_instruction(FireInstruction::PushHeapRef(module_ptr), pos.clone());

        match declaration {
            FireDeclaration::Var(declaration) => match &declaration.value.value {
                Some(value) => match generate_expression(env, context, value) {
                    Ok(()) => {}
                    Err(e) => return Err(e),
                },
                None => {
                    context.push_const_and_const_instruction(
                        env,
                        FireValue::Cell(FireCell::Nil),
                        pos.clone(),
                    );
                }
            },

            FireDeclaration::As(declaration) => {
                match generate_expression(env, context, &declaration.value.value) {
                    Ok(()) => {}
                    Err(e) => return Err(e),
                }
            }

            FireDeclaration::Function(declaration) => {
                let value = match generate_function_declaration_value(env, context, declaration) {
                    Ok(value) => value,
                    Err(e) => return Err(e),
                };

                context.push_const_and_const_instruction(env, FireValue::Box(value), pos.clone());
            }

            FireDeclaration::Operation(declaration) => {
                let value = match generate_operation_declaration_value(env, context, declaration) {
                    Ok(value) => value,
                    Err(e) => return Err(e),
                };

                context.push_const_and_const_instruction(env, FireValue::Box(value), pos.clone());
            }

            FireDeclaration::Type(declaration) => match &declaration.value.value {
                Some(value) => match generate_type_expression(env, context, value) {
                    Ok(()) => {}
                    Err(e) => return Err(e),
                },
                None => {
                    let literal = FireTypeLiteral {
                        supers: declaration.value.supers.clone(),
                        fields: declaration.value.fields.clone(),
                        functions: declaration.value.functions.clone(),
                    };

                    match generate_type_literal(env, context, &literal, pos.clone()) {
                        Ok(()) => {}
                        Err(e) => return Err(e),
                    }
                }
            },

            FireDeclaration::Module(declaration) => {
                match generate_module_declaration_value(env, context, declaration) {
                    Ok(()) => {}
                    Err(e) => return Err(e),
                }
            }
        }

        generate_make_immutable_if_needed(context, immutable, pos.clone());
        context.push_positioned_instruction(FireInstruction::Duplicate, pos.clone());
        context.push_positioned_instruction(FireInstruction::StoreLocal(local), pos.clone());
        context.push_positioned_instruction(FireInstruction::SetMember(name_ptr), pos);
        context.insert_local(name, local);
    }

    Ok(())
}

fn generate_global_type(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    declaration: &FirePositionedTypeDeclaration,
) -> Result<(), FireError> {
    let value_ptr = match get_allocated_global(env, context, &declaration.value.name.value) {
        Some(value) => *value.value(),
        None => {
            return Err(FireError::new_positioned_message(
                "global type was not allocated".to_string(),
                declaration.value.name.position.clone(),
            ));
        }
    };

    match &declaration.value.value {
        Some(value) => {
            context.push_positioned_instruction(
                FireInstruction::PushHeapRef(value_ptr),
                declaration.position.clone(),
            );

            match generate_type_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating global type".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(
                FireInstruction::StoreHeap,
                declaration.position.clone(),
            );
        }

        None => match generate_structured_global_type(env, context, value_ptr, declaration) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating structured global type".to_string(),
                )));
            }
        },
    }

    Ok(())
}

fn generate_global_as(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    declaration: &FirePositionedAsDeclaration,
) -> Result<(), FireError> {
    let value_ptr = match get_allocated_global(env, context, &declaration.value.name.value) {
        Some(value) => *value.value(),
        None => {
            return Err(FireError::new_positioned_message(
                "global as was not allocated".to_string(),
                declaration.value.name.position.clone(),
            ));
        }
    };

    context.push_positioned_instruction(
        FireInstruction::PushHeapRef(value_ptr),
        declaration.position.clone(),
    );

    match generate_expression(env, context, &declaration.value.value) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating global as".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::StoreHeap, declaration.position.clone());

    Ok(())
}

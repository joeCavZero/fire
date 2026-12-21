use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub fn generate_statements(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    statements: &Vec<FirePositionedStatement>,
) -> Result<(), FireError> {
    for statement in statements {
        match generate_statement(env, context, statement) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_statement".to_string(),
                )));
            }
        }
    }

    Ok(())
}

pub fn generate_statement(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    statement: &FirePositionedStatement,
) -> Result<(), FireError> {
    match &statement.value {
        FireStatement::Declaration(binded_declaration) => match binded_declaration {
            FireBinded::Mutable(declaration) => {
                generate_binded_local_declaration(env, context, declaration, false)
            }

            FireBinded::Immutable(declaration) => {
                generate_binded_local_declaration(env, context, declaration, true)
            }
        },
        FireStatement::Block(statements) => {
            context.push_scope();

            let result = generate_statements(env, context, statements);

            context.pop_scope();

            match result {
                Ok(()) => Ok(()),
                Err(e) => Err(e),
            }
        }

        FireStatement::Return(value) => {
            match value {
                Some(value) => match generate_expression(env, context, value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generate_statement".to_string(),
                        )));
                    }
                },
                None => {
                    context.push_const_and_const_instruction(
                        env,
                        FireValue::Cell(FireCell::Nil),
                        statement.position.clone(),
                    );
                }
            }

            context
                .push_positioned_instruction(FireInstruction::Return, statement.position.clone());
            Ok(())
        }

        FireStatement::Assign(assignment) => generate_assignment(env, context, assignment),

        FireStatement::Expression(expression) => {
            match generate_expression(env, context, expression) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_statement".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(FireInstruction::Pop, statement.position.clone());
            Ok(())
        }

        FireStatement::If(if_statement) => {
            generate_if_statement(env, context, if_statement, statement.position.clone())
        }

        FireStatement::Match(match_statement) => {
            generate_match_statement(env, context, match_statement, statement.position.clone())
        }

        FireStatement::While(while_statement) => {
            generate_while_statement(env, context, while_statement, statement.position.clone())
        }

        FireStatement::For(for_statement) => {
            generate_for_statement(env, context, for_statement, statement.position.clone())
        }

        FireStatement::ForEach(for_each) => {
            generate_for_each_statement(env, context, for_each, statement.position.clone())
        }

        FireStatement::Loop(body) => {
            generate_loop_statement(env, context, body, statement.position.clone())
        }

        FireStatement::Break => {
            if context.emit_break(statement.position.clone()) {
                Ok(())
            } else {
                Err(FireError::new_positioned_message(
                    "'break' used outside a loop".to_string(),
                    statement.position.clone(),
                ))
            }
        }

        FireStatement::Continue => {
            if context.emit_continue(statement.position.clone()) {
                Ok(())
            } else {
                Err(FireError::new_positioned_message(
                    "'continue' used outside a loop".to_string(),
                    statement.position.clone(),
                ))
            }
        }
    }
}

pub fn generate_scoped_statements(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    statements: &Vec<FirePositionedStatement>,
) -> Result<(), FireError> {
    context.push_scope();

    let result = generate_statements(env, context, statements);

    context.pop_scope();

    match result {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn generate_if_statement(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    statement: &FireIfStatement,
    pos: FirePosition,
) -> Result<(), FireError> {
    match generate_expression(env, context, &statement.condition) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_statement".to_string(),
            )));
        }
    }

    let false_jump = context.emit_jump_if_false(pos.clone());

    match generate_scoped_statements(env, context, &statement.then_branch) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_statement".to_string(),
            )));
        }
    }

    match &statement.else_branch {
        Some(else_branch) => {
            let end_jump = context.emit_jump(pos.clone());
            let else_start = context.bytecode.len();
            context.patch_jump(false_jump, else_start);

            match generate_scoped_statements(env, context, else_branch) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_statement".to_string(),
                    )));
                }
            }

            let end = context.bytecode.len();
            context.patch_jump(end_jump, end);
        }
        None => {
            let end = context.bytecode.len();
            context.patch_jump(false_jump, end);
        }
    }

    Ok(())
}

pub fn generate_match_statement(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    statement: &FireMatchStatement,
    pos: FirePosition,
) -> Result<(), FireError> {
    let matched_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &statement.value) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_statement".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::BindLocal(matched_local), pos.clone());

    let mut end_jumps = Vec::new();

    for arm in &statement.arms {
        context.push_positioned_instruction(
            FireInstruction::PushLocal(matched_local),
            arm.pattern.position.clone(),
        );

        match generate_expression(env, context, &arm.pattern) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_statement".to_string(),
                )));
            }
        }

        context.push_positioned_instruction(FireInstruction::Equals, arm.pattern.position.clone());

        let next_arm_jump = context.emit_jump_if_false(pos.clone());

        match generate_scoped_statements(env, context, &arm.body) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_statement".to_string(),
                )));
            }
        }

        let end_jump = context.emit_jump(pos.clone());
        end_jumps.push(end_jump);

        let next_arm = context.bytecode.len();
        context.patch_jump(next_arm_jump, next_arm);
    }

    match &statement.elsing {
        Some(body) => match generate_scoped_statements(env, context, body) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_statement".to_string(),
                )));
            }
        },
        None => {}
    }

    let end = context.bytecode.len();

    for jump in end_jumps {
        context.patch_jump(jump, end);
    }

    Ok(())
}

pub fn generate_make_immutable_if_needed(
    context: &mut FireGeneratorContext,
    immutable: bool,
    pos: FirePosition,
) {
    if immutable {
        context.push_positioned_instruction(FireInstruction::MakeImmutable, pos);
    }
}

pub fn generate_binded_local_declaration(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FireDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    match declaration {
        FireDeclaration::Var(variable) => {
            generate_local_variable(env, context, variable, immutable)
        }

        FireDeclaration::Function(declaration) => {
            generate_local_function_declaration(env, context, declaration, immutable)
        }

        FireDeclaration::Operation(declaration) => {
            generate_local_operation_declaration(env, context, declaration, immutable)
        }

        FireDeclaration::Type(declaration) => {
            generate_local_type_declaration(env, context, declaration, immutable)
        }

        FireDeclaration::Module(declaration) => {
            generate_local_module_declaration(env, context, declaration, immutable)
        }
    }
}

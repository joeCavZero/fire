use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub fn generate_while_statement(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    statement: &FireWhileStatement,
    pos: FirePosition,
) -> Result<(), FireError> {
    let condition_start = context.bytecode.len();

    match generate_expression(env, context, &statement.condition) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_loops".to_string(),
            )));
        }
    }

    let end_jump = context.emit_jump_if_false(pos.clone());
    context.push_loop(Some(condition_start));

    let body_result = generate_scoped_statements(env, context, &statement.body);

    match body_result {
        Ok(()) => {}
        Err(e) => {
            context.pop_loop();
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_loops".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::Jump(condition_start), pos);

    let end = context.bytecode.len();
    context.patch_jump(end_jump, end);

    let loop_context = match context.pop_loop() {
        Some(loop_context) => loop_context,
        None => {
            return Err(FireError::new_positioned_message(
                "missing while loop generation context".to_string(),
                statement.condition.position.clone(),
            ));
        }
    };

    context.patch_loop(loop_context, end, condition_start);

    Ok(())
}

pub fn generate_loop_statement(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    body: &Vec<FirePositionedStatement>,
    pos: FirePosition,
) -> Result<(), FireError> {
    let loop_start = context.bytecode.len();
    context.push_loop(Some(loop_start));

    let body_result = generate_scoped_statements(env, context, body);

    match body_result {
        Ok(()) => {}
        Err(e) => {
            context.pop_loop();
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_loops".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::Jump(loop_start), pos);

    let end = context.bytecode.len();
    let loop_context = match context.pop_loop() {
        Some(loop_context) => loop_context,
        None => {
            return Err(FireError::SyntaxError(
                "missing loop generation context".to_string(),
            ));
        }
    };

    context.patch_loop(loop_context, end, loop_start);
    Ok(())
}

pub fn generate_for_statement(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    statement: &FireForStatement,
    pos: FirePosition,
) -> Result<(), FireError> {
    context.push_scope();

    match &statement.initializer {
        Some(initializer) => match generate_statement(env, context, initializer) {
            Ok(()) => {}
            Err(e) => {
                context.pop_scope();
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_loops".to_string(),
                )));
            }
        },
        None => {}
    }

    let condition_start = context.bytecode.len();
    let end_jump = match &statement.condition {
        Some(condition) => {
            match generate_expression(env, context, condition) {
                Ok(()) => {}
                Err(e) => {
                    context.pop_scope();
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generate_loops".to_string(),
                    )));
                }
            }

            Some(context.emit_jump_if_false(pos.clone()))
        }
        None => None,
    };

    context.push_loop(None);

    let body_result = generate_scoped_statements(env, context, &statement.body);

    match body_result {
        Ok(()) => {}
        Err(e) => {
            context.pop_loop();
            context.pop_scope();
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_loops".to_string(),
            )));
        }
    }

    let increment_start = context.bytecode.len();

    match &statement.increment {
        Some(increment) => match generate_statement(env, context, increment) {
            Ok(()) => {}
            Err(e) => {
                context.pop_loop();
                context.pop_scope();
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generate_loops".to_string(),
                )));
            }
        },
        None => {}
    }

    context.push_positioned_instruction(FireInstruction::Jump(condition_start), pos);

    let end = context.bytecode.len();

    match end_jump {
        Some(end_jump) => {
            context.patch_jump(end_jump, end);
        }
        None => {}
    }

    let loop_context = match context.pop_loop() {
        Some(loop_context) => loop_context,
        None => {
            context.pop_scope();
            return Err(FireError::SyntaxError(
                "missing for loop generation context".to_string(),
            ));
        }
    };

    context.patch_loop(loop_context, end, increment_start);
    context.pop_scope();

    Ok(())
}

/// `for each [position,] value in iterable { body }`:
///
/// ```text
///     iterable; IterStart; BindLocal(version); BindLocal(it)
///     0; BindLocal(index)
/// next:
///     it; version; index; IterNext; JumpIfFalse(end)
///     [it; index; IterKey; MakeImmutable; BindLocal(position)]
///     it; index; IterValue; MakeImmutable; BindLocal(value)
///     body
/// step:                                   // `continue` jumps here
///     index; 1; Add; BindLocal(index); Jump(next)
/// end:                                    // `break` jumps here
/// ```
///
/// Like every declaration, the hidden locals and the loop variables use
/// `BindLocal`, which creates a new binding even when the slot held a const
/// from a previous iteration or scope.
pub fn generate_for_each_statement(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    statement: &FireForEachStatement,
    pos: FirePosition,
) -> Result<(), FireError> {
    context.push_scope();

    let iterable_local = generate_reserved_temporary_local(env, context, pos.clone());
    let version_local = generate_reserved_temporary_local(env, context, pos.clone());
    let index_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &statement.iterable) {
        Ok(()) => {}
        Err(e) => {
            context.pop_scope();
            return Err(e.push(FireError::InvalidState(
                "failed while generating the for each iterable".to_string(),
            )));
        }
    }

    let iterable_pos = statement.iterable.position.clone();

    context.push_positioned_instruction(FireInstruction::IterStart, iterable_pos.clone());
    context.push_positioned_instruction(FireInstruction::BindLocal(version_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::BindLocal(iterable_local), pos.clone());

    context.push_const_and_const_instruction(env, FireValue::Cell(FireCell::Int(0)), pos.clone());
    context.push_positioned_instruction(FireInstruction::BindLocal(index_local), pos.clone());

    let next_start = context.bytecode.len();

    context.push_positioned_instruction(FireInstruction::PushLocal(iterable_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(version_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(index_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::IterNext, iterable_pos.clone());

    let end_jump = context.emit_jump_if_false(pos.clone());

    context.push_scope();

    let mut bindings = Vec::new();

    if let Some(position_name) = &statement.position_name {
        bindings.push((position_name, FireInstruction::IterKey));
    }

    bindings.push((&statement.value_name, FireInstruction::IterValue));

    for (name, instruction) in bindings {
        let name_pos = name.name.position.clone();

        context.push_positioned_instruction(
            FireInstruction::PushLocal(iterable_local),
            name_pos.clone(),
        );
        context
            .push_positioned_instruction(FireInstruction::PushLocal(index_local), name_pos.clone());
        context.push_positioned_instruction(instruction, name_pos.clone());
        context.push_positioned_instruction(FireInstruction::MakeImmutable, name_pos.clone());

        let local = context.create_local(name.name.value.clone());
        context.mark_local_const(name.name.value.clone());

        context.push_positioned_instruction(FireInstruction::BindLocal(local), name_pos);
    }

    context.push_loop(None);

    let body_result = generate_scoped_statements(env, context, &statement.body);

    match body_result {
        Ok(()) => {}
        Err(e) => {
            context.pop_loop();
            context.pop_scope();
            context.pop_scope();
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_loops".to_string(),
            )));
        }
    }

    context.pop_scope();

    let step_start = context.bytecode.len();

    context.push_positioned_instruction(FireInstruction::PushLocal(index_local), pos.clone());
    context.push_const_and_const_instruction(env, FireValue::Cell(FireCell::Int(1)), pos.clone());
    context.push_positioned_instruction(FireInstruction::Add, pos.clone());
    context.push_positioned_instruction(FireInstruction::BindLocal(index_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::Jump(next_start), pos.clone());

    let end = context.bytecode.len();
    context.patch_jump(end_jump, end);

    let loop_context = match context.pop_loop() {
        Some(loop_context) => loop_context,
        None => {
            context.pop_scope();
            return Err(FireError::SyntaxError(
                "missing for each loop generation context".to_string(),
            ));
        }
    };

    context.patch_loop(loop_context, end, step_start);
    context.pop_scope();

    Ok(())
}

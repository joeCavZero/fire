use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub fn generate_operation_declaration_value(
    env: &mut FireEnv,
    context: &FireGeneratorContext,
    declaration: &FirePositionedOperationDeclaration,
) -> Result<FireBox, FireError> {
    generate_operation_value(
        env,
        context,
        &declaration.value.params,
        &declaration.value.body,
        declaration.position.clone(),
    )
}

pub fn generate_operation_value(
    env: &mut FireEnv,
    parent_context: &FireGeneratorContext,
    params: &Vec<FirePositionedFunctionParam>,
    body: &Vec<FirePositionedStatement>,
    pos: FirePosition,
) -> Result<FireBox, FireError> {
    let mut context = parent_context.new_child_context();

    for param in params {
        context.create_local(param.value.name.value.clone());
    }
    context.mark_frame_prefix_locals();

    match generate_statements(env, &mut context, body) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_operation".to_string(),
            )));
        }
    }

    context.prepend_frame_local_reserves(pos.clone());
    context.push_const_and_const_instruction(env, FireValue::Cell(FireCell::Nil), pos.clone());
    context.push_positioned_instruction(FireInstruction::Return, pos);
    debug_assert_eq!(context.bytecode.len(), context.positions.len());

    Ok(FireBox::Operation(FireOperation::Bytecode(
        FireBytecodeOperation {
            bytecode: context.bytecode,
            positions: context.positions,
            consts: context.consts,
            using_values: Vec::new(),
        },
    )))
}

pub fn generate_operation_call(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    left: &FirePositionedExpression,
    operation: &FirePositionedExpression,
    right: &FirePositionedExpression,
    pos: FirePosition,
) -> Result<(), FireError> {
    match generate_expression(env, context, operation) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_operation".to_string(),
            )));
        }
    }

    match generate_expression(env, context, left) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_operation".to_string(),
            )));
        }
    }

    match generate_expression(env, context, right) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_operation".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::OperationCall, pos);

    Ok(())
}

pub fn generate_local_operation_declaration(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedOperationDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    let value = match generate_operation_declaration_value(env, context, declaration) {
        Ok(value) => value,
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_operation".to_string(),
            )));
        }
    };

    context.push_const_and_const_instruction(
        env,
        FireValue::Box(value),
        declaration.position.clone(),
    );
    generate_make_immutable_if_needed(context, immutable, declaration.position.clone());
    let local = context.create_local(declaration.value.name.value.clone());

    if immutable {
        context.mark_local_const(declaration.value.name.value.clone());
    }
    context.push_positioned_instruction(
        FireInstruction::BindLocal(local),
        declaration.position.clone(),
    );

    Ok(())
}

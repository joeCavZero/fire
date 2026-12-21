use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub fn generate_script_using(
    env: &mut FireEnv,
    statements: &Vec<FirePositioned<FireStatement>>,
    using_unit: &FireUnit,
) -> Result<FireUnit, FireError> {
    let mut context = FireGeneratorContext::new();
    context.use_globals(env, using_unit.globals().clone());

    match generate_statements(env, &mut context, statements) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generate_script".to_string(),
            )));
        }
    }

    let terminal_pos = match statements.last() {
        Some(statement) => statement.position.clone(),
        // An empty script has no source node to associate with its synthetic return.
        None => FirePosition::new(0, 0, None),
    };
    let script_function = create_anonymous_bytecode_function(
        env,
        context,
        FireBytecodeFunctionParams::Fixed(0),
        terminal_pos,
    );

    let mut unit = FireUnit::empty(script_function);
    unit.use_unit(using_unit);

    Ok(unit)
}

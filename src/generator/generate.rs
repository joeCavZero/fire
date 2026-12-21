use crate::core::*;
pub use crate::generator::generate_expression::*;
pub use crate::generator::generate_function::*;
pub use crate::generator::generate_literal::*;
pub use crate::generator::generate_loops::*;
pub use crate::generator::generate_operation::*;
pub use crate::generator::generate_program::*;
pub use crate::generator::generate_script::*;
pub use crate::generator::generate_statement::*;
pub use crate::generator::generator_utils::*;
use crate::parser::*;

pub fn generate_ast(env: &mut FireEnv, ast: &FireAST) -> Result<FireUnit, FireError> {
    let using_unit = FireUnit::library();

    generate_ast_using(env, ast, &using_unit)
}

/// Generates the bytecode of `ast`. Errors are returned as semantic
/// diagnostics (`FireError::Diagnostic`, or `FireError::Diagnostics` when
/// there are several).
pub fn generate_ast_using(
    env: &mut FireEnv,
    ast: &FireAST,
    using_unit: &FireUnit,
) -> Result<FireUnit, FireError> {
    let result = match ast {
        FireAST::Script(statements) => generate_script_using(env, statements, using_unit),

        FireAST::Program(declarations) => generate_program_using(env, declarations, using_unit),
    };

    result.map_err(|e| FireDiagnostic::into_error(FireDiagnosticKind::Semantic, e))
}

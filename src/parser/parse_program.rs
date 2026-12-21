use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_statement::*;
use crate::parser::parser::*;

pub fn parse_program(ptokens: Vec<FirePositionedToken>) -> Result<FireAST, FireError> {
    let mut ptokens_iter: FirePeekablePositionedToken = ptokens.iter().peekable();
    let mut declarations = Vec::new();

    while ptokens_iter.peek().is_some() {
        let statement = match parse_statement(&mut ptokens_iter) {
            Ok(stmt) => stmt,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_program".to_string(),
                )));
            }
        };

        match statement.value {
            FireStatement::Declaration(declaration) => {
                declarations.push(declaration);
            }
            _ => {
                return Err(FireError::new_positioned_message(
                    "program mode only accepts declarations".to_string(),
                    statement.position.clone(),
                ));
            }
        }
    }

    Ok(FireAST::Program(declarations))
}

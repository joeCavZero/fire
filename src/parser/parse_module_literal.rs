use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;

pub fn parse_module_literal(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let mod_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected module literal".to_string(),
            ));
        }
    };

    match &mod_token.value {
        FireToken::Mod => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'mod'".to_string(),
                mod_token.position.clone(),
            ));
        }
    }

    let body = match parse_declaration_body(ptokens) {
        Ok(body) => body,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_module_literal".to_string(),
            )));
        }
    };

    literal_expr(
        FireLiteral::Module(FireModuleLiteral { body }),
        mod_token.position.clone(),
    )
}

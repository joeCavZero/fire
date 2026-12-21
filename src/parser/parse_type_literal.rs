use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parse_type_declaration_statement::*;
use crate::parser::parser::*;

pub fn parse_type_literal(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let type_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected type literal".to_string()));
        }
    };

    match &type_token.value {
        FireToken::Type => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'type'".to_string(),
                type_token.position.clone(),
            ));
        }
    }

    let supers = match parse_type_supers(ptokens) {
        Ok(supers) => supers,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_literal".to_string(),
            )));
        }
    };

    let (fields, functions) = match parse_type_members(ptokens) {
        Ok(members) => members,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_literal".to_string(),
            )));
        }
    };

    literal_expr(
        FireLiteral::Type(FireTypeLiteral {
            supers,
            fields,
            functions,
        }),
        type_token.position.clone(),
    )
}

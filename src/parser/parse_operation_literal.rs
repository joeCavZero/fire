use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parse_function_params::*;
use crate::parser::parse_operation_declaration_statement::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::block_statements;

pub fn parse_operation_literal(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let oper_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected operation literal".to_string(),
            ));
        }
    };

    match &oper_token.value {
        FireToken::Oper => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'oper'".to_string(),
                oper_token.position.clone(),
            ));
        }
    }

    let params = match parse_function_params_declaration(ptokens) {
        Ok(params) => params,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_operation_literal".to_string(),
            )));
        }
    };

    if params.len() != 2 {
        return Err(FireError::new_positioned_message(
            "operation literals require exactly two parameters".to_string(),
            oper_token.position.clone(),
        ));
    }

    let return_type = match parse_optional_arrow_return_type(
        ptokens,
        "failed while parsing parse_operation_literal",
    ) {
        Ok(return_type) => return_type,
        Err(e) => return Err(e),
    };

    let body_statement = match parse_block_statement(ptokens) {
        Ok(statement) => statement,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_operation_literal".to_string(),
            )));
        }
    };

    let body = match block_statements(body_statement, "expected operation body".to_string()) {
        Ok(body) => body,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_operation_literal".to_string(),
            )));
        }
    };

    literal_expr(
        FireLiteral::Operation(FireOperationLiteral {
            params,
            return_type,
            body,
        }),
        oper_token.position.clone(),
    )
}

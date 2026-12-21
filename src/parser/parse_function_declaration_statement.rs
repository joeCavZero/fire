use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parse_function_params::*;
use crate::parser::parse_type_expression::*;
use crate::parser::parser::*;

pub fn parse_function_declaration_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let func_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected function declaration".to_string(),
            ));
        }
    };

    match &func_token.value {
        FireToken::Func => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'func'".to_string(),
                func_token.position.clone(),
            ));
        }
    }

    let name = match parse_function_name(ptokens, &func_token.position) {
        Ok(name) => name,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_function_declaration_statement".to_string(),
            )));
        }
    };

    let params = match parse_function_params_declaration(ptokens) {
        Ok(params) => params,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_function_declaration_statement".to_string(),
            )));
        }
    };

    let has_return_type = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Arrow => true,
            _ => false,
        },
        None => false,
    };

    let return_type = if has_return_type {
        ptokens.next();

        match parse_type_expression(ptokens) {
            Ok(type_expression) => Some(type_expression),
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_function_declaration_statement".to_string(),
                )));
            }
        }
    } else {
        None
    };

    match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::LeftCurlyBrace => {}
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected function body".to_string(),
                    token.position.clone(),
                ));
            }
        },
        None => {
            return Err(FireError::new_positioned_message(
                "expected function body".to_string(),
                func_token.position.clone(),
            ));
        }
    }

    let body_statement = match parse_block_statement(ptokens) {
        Ok(statement) => statement,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_function_declaration_statement".to_string(),
            )));
        }
    };

    let body = match body_statement.value {
        FireStatement::Block(statements) => statements,
        _ => {
            return Err(FireError::new_positioned_message(
                "expected function body".to_string(),
                body_statement.position.clone(),
            ));
        }
    };

    let declaration = FirePositioned {
        value: FireFunctionDeclaration {
            name,
            params,
            return_type,
            body,
        },
        position: func_token.position.clone(),
    };

    Ok(FirePositioned {
        value: FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Function(
            declaration,
        ))),
        position: func_token.position.clone(),
    })
}

fn parse_function_name(
    ptokens: &mut FirePeekablePositionedToken,
    func_position: &FirePosition,
) -> Result<FirePositioned<String>, FireError> {
    let token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::new_positioned_message(
                "expected function name".to_string(),
                func_position.clone(),
            ));
        }
    };

    match &token.value {
        FireToken::Identifier(name) => Ok(FirePositioned {
            value: name.clone(),
            position: token.position.clone(),
        }),
        _ => Err(FireError::new_positioned_message(
            "expected function name".to_string(),
            token.position.clone(),
        )),
    }
}

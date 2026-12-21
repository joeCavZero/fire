use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::expect_identifier;

pub fn parse_object_literal(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected object literal".to_string(),
            ));
        }
    };

    match &open_token.value {
        FireToken::LeftCurlyBrace => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected '{'".to_string(),
                open_token.position.clone(),
            ));
        }
    }

    let fields = match parse_object_fields(ptokens, open_token.position.clone()) {
        Ok(fields) => fields,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_object_literal".to_string(),
            )));
        }
    };

    literal_expr(FireLiteral::Object(fields), open_token.position.clone())
}

pub fn parse_object_fields(
    ptokens: &mut FirePeekablePositionedToken,
    open_position: FirePosition,
) -> Result<Vec<FireObjectFieldLiteral>, FireError> {
    let mut fields = Vec::new();

    loop {
        let token = match ptokens.peek() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    "expected '}'".to_string(),
                    open_position,
                ));
            }
        };

        match &token.value {
            FireToken::RightCurlyBrace => {
                ptokens.next();
                break;
            }
            _ => {}
        }

        let name = match expect_identifier(
            ptokens,
            "expected object field name".to_string(),
            open_position.clone(),
        ) {
            Ok(name) => name,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_object_literal".to_string(),
                )));
            }
        };

        let equals_token = match ptokens.next() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    "expected '='".to_string(),
                    name.position.clone(),
                ));
            }
        };

        match &equals_token.value {
            FireToken::Equals => {}
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected '='".to_string(),
                    equals_token.position.clone(),
                ));
            }
        }

        let value = match parse_expression(ptokens) {
            Ok(expression) => expression,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_object_literal".to_string(),
                )));
            }
        };

        fields.push(FireObjectFieldLiteral { name, value });

        let separator = match ptokens.next() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    "expected ',' or '}'".to_string(),
                    open_position,
                ));
            }
        };

        match &separator.value {
            FireToken::Comma => {}
            FireToken::RightCurlyBrace => break,
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected ',' or '}'".to_string(),
                    separator.position.clone(),
                ));
            }
        }
    }

    Ok(fields)
}

use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::expect_identifier;

/// The fields of a type construction, after its `{`: `x = 1, y = 2}`.
/// Unlike a map literal, the name on the left is always a field name, never an
/// expression. Setting the same field twice is an error; fields that the type
/// does not declare are rejected at runtime (`InitField`).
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
                    "failed while parsing parse_object_fields".to_string(),
                )));
            }
        };

        if fields
            .iter()
            .any(|field: &FireObjectFieldLiteral| field.name.value == name.value)
        {
            return Err(FireError::new_positioned_message(
                format!(
                    "the field '{}' is set twice in this construction: set each field once",
                    name.value
                ),
                name.position.clone(),
            ));
        }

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
                    "failed while parsing parse_object_fields".to_string(),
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

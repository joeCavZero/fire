use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_statement::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

pub fn parse_block_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected block statement".to_string(),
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

    let mut statements = Vec::new();

    loop {
        skip_empty_statements(ptokens);

        let token = match ptokens.peek() {
            Some(token) => token,
            None => {
                return Err(FireError::new_positioned_message(
                    "expected '}'".to_string(),
                    open_token.position.clone(),
                ));
            }
        };

        match &token.value {
            FireToken::RightCurlyBrace => {
                ptokens.next();
                break;
            }
            _ => {
                let statement = match parse_statement(ptokens) {
                    Ok(statement) => statement,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_block_statement".to_string(),
                        )));
                    }
                };

                statements.push(statement);
            }
        }
    }

    Ok(FirePositioned {
        value: FireStatement::Block(statements),
        position: open_token.position.clone(),
    })
}

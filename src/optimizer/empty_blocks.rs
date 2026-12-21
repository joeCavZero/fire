use crate::core::*;
use crate::parser::*;

pub fn remove_empty_block_statements(
    statements: Vec<FirePositionedStatement>,
) -> Result<Vec<FirePositionedStatement>, FireError> {
    let mut cleaned = Vec::new();

    for statement in statements {
        if statement_is_empty_block(&statement) {
            continue;
        }

        cleaned.push(statement);
    }

    Ok(cleaned)
}

pub fn empty_statements_to_none(
    statements: Option<Vec<FirePositionedStatement>>,
) -> Result<Option<Vec<FirePositionedStatement>>, FireError> {
    match statements {
        Some(statements) => {
            if statements.is_empty() {
                Ok(None)
            } else {
                Ok(Some(statements))
            }
        }

        None => Ok(None),
    }
}

pub fn statement_is_empty_block(statement: &FirePositionedStatement) -> bool {
    match &statement.value {
        FireStatement::Block(statements) => statements.is_empty(),
        _ => false,
    }
}

pub fn statements_are_empty(statements: &Vec<FirePositionedStatement>) -> bool {
    statements.is_empty()
}

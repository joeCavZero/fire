use crate::core::*;
use crate::parser::*;

pub fn remove_unreachable_statements(
    statements: Vec<FirePositionedStatement>,
) -> Result<Vec<FirePositionedStatement>, FireError> {
    let mut reachable = Vec::new();
    let mut stopped = false;

    for statement in statements {
        if stopped {
            continue;
        }

        stopped = statement_stops_flow(&statement);
        reachable.push(statement);
    }

    Ok(reachable)
}

pub fn statement_stops_flow(statement: &FirePositionedStatement) -> bool {
    match &statement.value {
        FireStatement::Return(_) => true,

        FireStatement::Break => true,

        FireStatement::Continue => true,

        FireStatement::Block(statements) => block_stops_flow(statements),

        FireStatement::If(statement) => {
            let then_stops = block_stops_flow(&statement.then_branch);

            let else_stops = match &statement.else_branch {
                Some(statements) => block_stops_flow(statements),
                None => false,
            };

            then_stops && else_stops
        }

        FireStatement::Match(statement) => {
            if statement.arms.is_empty() {
                return false;
            }

            let elsing = match &statement.elsing {
                Some(statements) => statements,
                None => return false,
            };

            if !block_stops_flow(elsing) {
                return false;
            }

            for arm in &statement.arms {
                if !block_stops_flow(&arm.body) {
                    return false;
                }
            }

            true
        }

        FireStatement::While(_) => false,
        FireStatement::For(_) => false,
        FireStatement::ForEach(_) => false,
        FireStatement::Loop(_) => false,

        FireStatement::Declaration(_) => false,
        FireStatement::Assign(_) => false,
        FireStatement::Expression(_) => false,
    }
}

pub fn block_stops_flow(statements: &Vec<FirePositionedStatement>) -> bool {
    let last = match statements.last() {
        Some(statement) => statement,
        None => return false,
    };

    statement_stops_flow(last)
}

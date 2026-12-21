use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_statement::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

pub fn parse_script(ptokens: Vec<FirePositionedToken>) -> Result<FireAST, FireError> {
    let mut ptokens_iter: FirePeekablePositionedToken = ptokens.iter().peekable();
    let mut statements = Vec::new();

    loop {
        skip_empty_statements(&mut ptokens_iter);

        if ptokens_iter.peek().is_none() {
            break;
        }

        let statement = match parse_statement(&mut ptokens_iter) {
            Ok(statement) => statement,
            Err(e) => {
                return Err(finish_syntax_error(e, &ptokens));
            }
        };

        statements.push(statement);
    }

    Ok(FireAST::Script(statements))
}

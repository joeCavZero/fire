use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parse_break_statement::*;
use crate::parser::parse_continue_statement::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_expression_statement::*;
use crate::parser::parse_for_statement::*;
use crate::parser::parse_if_statement::*;
use crate::parser::parse_loop_statement::*;
use crate::parser::parse_match_statement::*;
use crate::parser::parse_return_statement::*;
use crate::parser::parse_while_statement::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

/// Parses one statement, including its terminating `;` when the statement
/// requires one. Block statements (func, if, while, for, mod, type...) take no `;`.
pub fn parse_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    match parse_terminated_statement(ptokens, parse_unterminated_statement) {
        Ok(statement) => Ok(statement),
        Err(e) => Err(e.push(FireError::SyntaxError(
            "failed while parsing parse_statement".to_string(),
        ))),
    }
}

fn parse_unterminated_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let token = match ptokens.peek() {
        Some(t) => t,
        None => {
            return Err(FireError::SyntaxError("expected statement".to_string()));
        }
    };

    match &token.value {
        FireToken::LeftCurlyBrace => parse_block_statement(ptokens),

        FireToken::Const
        | FireToken::Var
        | FireToken::Func
        | FireToken::Type
        | FireToken::Mod
        | FireToken::Oper => parse_declaration_statement(ptokens),

        FireToken::Return => parse_return_statement(ptokens),

        FireToken::If => parse_if_statement(ptokens),

        FireToken::Match => parse_match_statement(ptokens),

        FireToken::While => parse_while_statement(ptokens),

        FireToken::For => parse_for_statement(ptokens),

        FireToken::Loop => parse_loop_statement(ptokens),

        FireToken::Break => parse_break_statement(ptokens),

        FireToken::Continue => parse_continue_statement(ptokens),

        _ => parse_expression_statement(ptokens),
    }
}

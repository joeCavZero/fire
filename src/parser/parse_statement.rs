use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_block_statement::*;
use crate::parser::parse_break_statement::*;
use crate::parser::parse_continue_statement::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parse_expression_statement::*;
use crate::parser::parse_for_statement::*;
use crate::parser::parse_if_statement::*;
use crate::parser::parse_loop_statement::*;
use crate::parser::parse_map_literal::*;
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
        FireToken::LeftCurlyBrace => {
            let position = token.position.clone();

            if is_map_literal_statement_ahead(ptokens) {
                return Err(FireError::new_positioned_message(
                    "a statement cannot start with a map literal: '{' at the start of a statement opens a block. Wrap the map in parentheses ('({\"a\" = 1}).len();') or assign it first ('var m = {\"a\" = 1};')"
                        .to_string(),
                    position,
                ));
            }

            parse_block_statement(ptokens)
        }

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

/// `{"a" = 1}.len();`: a `{` that starts a statement always opens a block, but
/// when what follows reads as a whole map literal continued by an operator,
/// `.`, `[`, `(`, `as` or `;`, the author meant a map expression.
fn is_map_literal_statement_ahead(ptokens: &FirePeekablePositionedToken) -> bool {
    let mut lookahead = ptokens.clone();

    match parse_map_literal(&mut lookahead) {
        Ok(_) => {}
        Err(_) => return false,
    }

    match lookahead.peek() {
        Some(token) => match &token.value {
            FireToken::Dot
            | FireToken::LeftBracket
            | FireToken::LeftParenthesis
            | FireToken::As
            | FireToken::Semicolon
            | FireToken::Equals => true,
            other => binary_operator_from_token(other).is_some(),
        },
        None => false,
    }
}

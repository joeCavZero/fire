use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_declaration_statement::*;
use crate::parser::parse_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

pub fn parse_type_declaration_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let type_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected type declaration".to_string(),
            ));
        }
    };

    match &type_token.value {
        FireToken::Type => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'type'".to_string(),
                type_token.position.clone(),
            ));
        }
    }

    let name = match expect_identifier(
        ptokens,
        "expected type name".to_string(),
        type_token.position.clone(),
    ) {
        Ok(name) => name,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_declaration_statement".to_string(),
            )));
        }
    };

    let supers = match parse_type_supers(ptokens) {
        Ok(supers) => supers,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_declaration_statement".to_string(),
            )));
        }
    };

    let (fields, functions) = match parse_type_members(ptokens) {
        Ok(members) => members,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_declaration_statement".to_string(),
            )));
        }
    };

    let declaration = FirePositioned {
        value: FireTypeDeclaration {
            name,
            value: None,
            supers,
            fields,
            functions,
        },
        position: type_token.position.clone(),
    };

    Ok(FirePositioned {
        value: FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Type(declaration))),
        position: type_token.position.clone(),
    })
}

pub fn parse_type_supers(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<Vec<FirePositionedExpression>, FireError> {
    let has_supers = match ptokens.peek() {
        Some(token) => match &token.value {
            FireToken::Colon => true,
            _ => false,
        },
        None => false,
    };

    if !has_supers {
        return Ok(Vec::new());
    }

    ptokens.next();
    let mut supers = Vec::new();

    loop {
        let super_expression = match parse_type_super_expression(ptokens) {
            Ok(expression) => expression,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_type_declaration_statement".to_string(),
                )));
            }
        };

        supers.push(super_expression);

        let token = match ptokens.peek() {
            Some(token) => token,
            None => {
                return Err(FireError::SyntaxError("expected type body".to_string()));
            }
        };

        match &token.value {
            FireToken::Comma => {
                ptokens.next();
            }
            FireToken::LeftCurlyBrace => break,
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected ',' or '{'".to_string(),
                    token.position.clone(),
                ));
            }
        }
    }

    Ok(supers)
}

fn parse_type_super_expression(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedExpression, FireError> {
    let mut lookahead = ptokens.clone();
    let mut tokens = Vec::new();
    let mut parenthesis_depth = 0usize;
    let mut bracket_depth = 0usize;

    loop {
        let token = match lookahead.next() {
            Some(token) => token,
            None => break,
        };

        let is_delimiter = if parenthesis_depth == 0 && bracket_depth == 0 {
            match &token.value {
                FireToken::Comma | FireToken::LeftCurlyBrace => true,
                _ => false,
            }
        } else {
            false
        };

        if is_delimiter {
            break;
        }

        match &token.value {
            FireToken::LeftParenthesis => {
                parenthesis_depth += 1;
            }
            FireToken::RightParenthesis => {
                if parenthesis_depth > 0 {
                    parenthesis_depth -= 1;
                }
            }
            FireToken::LeftBracket => {
                bracket_depth += 1;
            }
            FireToken::RightBracket => {
                if bracket_depth > 0 {
                    bracket_depth -= 1;
                }
            }
            _ => {}
        }

        tokens.push(token.clone());
    }

    if tokens.is_empty() {
        let position = match ptokens.peek() {
            Some(token) => token.position.clone(),
            None => {
                return Err(FireError::SyntaxError("expected super type".to_string()));
            }
        };

        return Err(FireError::new_positioned_message(
            "expected super type".to_string(),
            position,
        ));
    }

    let mut super_tokens = tokens.iter().peekable();
    let expression = match parse_expression(&mut super_tokens) {
        Ok(expression) => expression,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_type_declaration_statement".to_string(),
            )));
        }
    };

    let remaining = match super_tokens.peek() {
        Some(token) => Some((*token).clone()),
        None => None,
    };

    match remaining {
        Some(token) => {
            return Err(FireError::new_positioned_message(
                "expected ',' or '{'".to_string(),
                token.position.clone(),
            ));
        }
        None => {}
    }

    let mut consumed = 0usize;

    while consumed < tokens.len() {
        match ptokens.next() {
            Some(_) => {
                consumed += 1;
            }
            None => {
                return Err(FireError::new_positioned_message(
                    "expected super type".to_string(),
                    expression.position.clone(),
                ));
            }
        }
    }

    Ok(expression)
}

pub fn parse_type_members(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<
    (
        Vec<FireBinded<FirePositionedVariableDeclaration>>,
        Vec<FireBinded<FirePositionedFunctionDeclaration>>,
    ),
    FireError,
> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError("expected type body".to_string()));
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

    let mut fields = Vec::new();
    let mut functions = Vec::new();

    loop {
        skip_empty_statements(ptokens);

        let token = match ptokens.peek() {
            Some(token) => (*token).clone(),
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

            FireToken::Var | FireToken::Func | FireToken::Const => {
                let start = ptokens.clone();

                let declaration = match parse_binded_declaration(ptokens) {
                    Ok(declaration) => declaration,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_type_declaration_statement".to_string(),
                        )));
                    }
                };

                let terminator = match &declaration {
                    FireBinded::Mutable(declaration) | FireBinded::Immutable(declaration) => {
                        declaration_terminator_description(declaration)
                    }
                };

                match terminator {
                    Some(what) => {
                        let position = match last_consumed_position(&start, ptokens) {
                            Some(position) => position,
                            None => token.position.clone(),
                        };

                        match expect_semicolon(ptokens, what, position) {
                            Ok(()) => {}
                            Err(e) => {
                                return Err(e.push(FireError::SyntaxError(
                                    "failed while parsing parse_type_declaration_statement"
                                        .to_string(),
                                )));
                            }
                        }
                    }
                    None => {}
                }

                match declaration {
                    FireBinded::Mutable(FireDeclaration::Var(declaration)) => {
                        for field in split_fields(declaration) {
                            fields.push(FireBinded::Mutable(field));
                        }
                    }
                    FireBinded::Immutable(FireDeclaration::Var(declaration)) => {
                        for field in split_fields(declaration) {
                            fields.push(FireBinded::Immutable(field));
                        }
                    }

                    FireBinded::Mutable(FireDeclaration::Function(function)) => {
                        functions.push(FireBinded::Mutable(function));
                    }
                    FireBinded::Immutable(FireDeclaration::Function(function)) => {
                        functions.push(FireBinded::Immutable(function));
                    }

                    _ => {
                        return Err(FireError::new_positioned_message(
                            "type body only accepts variable and function declarations".to_string(),
                            token.position.clone(),
                        ));
                    }
                }
            }

            _ => {
                return Err(FireError::new_positioned_message(
                    "type body only accepts variable and function declarations".to_string(),
                    token.position.clone(),
                ));
            }
        }
    }

    Ok((fields, functions))
}

/// `var a, b: int = 1;` in a type body declares one field per name, each with
/// its own initializer (nil when missing). Field initializers do not see each
/// other, so splitting the list keeps its meaning.
fn split_fields(
    declaration: FirePositionedVariablesDeclaration,
) -> Vec<FirePositionedVariableDeclaration> {
    let mut values = declaration.value.values.into_iter();

    declaration
        .value
        .names
        .into_iter()
        .map(|name| FirePositioned {
            position: name.name.position.clone(),
            value: FireVariableDeclaration {
                name: name.name,
                type_hint: name.type_hint,
                value: values.next(),
            },
        })
        .collect()
}

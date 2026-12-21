use crate::core::*;
use crate::lexer::*;
use crate::parser::parse_expression::*;
use crate::parser::parse_function_declaration_statement::*;
use crate::parser::parse_module_declaration_statement::*;
use crate::parser::parse_operation_declaration_statement::*;
use crate::parser::parse_statement::*;
use crate::parser::parse_type_declaration_statement::*;
use crate::parser::parse_type_expression::*;
use crate::parser::parser::*;
use crate::parser::parser_utils::*;

pub fn parse_binded_declaration(
    tokens: &mut FirePeekablePositionedToken,
) -> Result<FireBindedDeclaration, FireError> {
    let is_const = matches!(tokens.peek().map(|t| &t.value), Some(FireToken::Const));

    if is_const {
        tokens.next();

        if matches!(tokens.peek().map(|t| &t.value), Some(FireToken::Var)) {
            let position = match tokens.peek() {
                Some(token) => token.position.clone(),
                None => FirePosition::new(0, 0, None),
            };

            return Err(FireError::new_positioned_message(
                "use `const name = value`, not `const var name = value`".to_string(),
                position,
            ));
        }
    }

    let declaration = if is_const {
        match parse_const_declaration(tokens) {
            Ok(v) => v,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_declaration_statement".to_string(),
                )));
            }
        }
    } else {
        match parse_mutable_declaration(tokens) {
            Ok(v) => v,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_declaration_statement".to_string(),
                )));
            }
        }
    };

    if is_const {
        Ok(FireBinded::Immutable(declaration))
    } else {
        Ok(FireBinded::Mutable(declaration))
    }
}

/// `var a [: T] (, b [: T])* [= x (, y)*]`, without the terminating ';'.
pub fn parse_variable_declaration_statement(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let var_token = match ptokens.next() {
        Some(t) => t,
        None => {
            return Err(FireError::SyntaxError(
                "expected variable declaration".to_string(),
            ));
        }
    };

    match &var_token.value {
        FireToken::Var => {}
        _ => {
            return Err(FireError::new_positioned_message(
                "expected 'var'".to_string(),
                var_token.position.clone(),
            ));
        }
    }

    let names = match parse_variable_names(ptokens, var_token.position.clone()) {
        Ok(names) => names,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_declaration_statement".to_string(),
            )));
        }
    };

    let has_equals = matches!(ptokens.peek().map(|t| &t.value), Some(FireToken::Equals));

    let values = if has_equals {
        ptokens.next();

        match parse_expression_list(ptokens) {
            Ok(values) => values,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_declaration_statement".to_string(),
                )));
            }
        }
    } else {
        Vec::new()
    };

    match check_value_count(names.len(), &values) {
        Ok(()) => {}
        Err(e) => return Err(e),
    }

    let positioned_declaration = FirePositioned {
        value: FireVariablesDeclaration {
            names,
            values,
            from_as: false,
        },
        position: var_token.position.clone(),
    };

    let stmt = FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Var(
        positioned_declaration,
    )));

    Ok(FirePositioned {
        value: stmt,
        position: var_token.position.clone(),
    })
}

/// Parses `name [: T] (, name [: T])*`: the names of a variable list
/// declaration, each with its own optional type hint.
pub fn parse_variable_names(
    ptokens: &mut FirePeekablePositionedToken,
    fallback_position: FirePosition,
) -> Result<Vec<FireVariableName>, FireError> {
    let mut names: Vec<FireVariableName> = Vec::new();

    loop {
        let position = match names.last() {
            Some(last) => last.name.position.clone(),
            None => fallback_position.clone(),
        };

        let name = match expect_identifier(ptokens, "expected variable name".to_string(), position)
        {
            Ok(name) => name,
            Err(e) => return Err(e),
        };

        let type_hint = if matches!(ptokens.peek().map(|t| &t.value), Some(FireToken::Colon)) {
            ptokens.next();

            match parse_type_hint(ptokens) {
                Ok(type_hint) => Some(type_hint),
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing variable type hint".to_string(),
                    )));
                }
            }
        } else {
            None
        };

        names.push(FireVariableName { name, type_hint });

        if matches!(ptokens.peek().map(|t| &t.value), Some(FireToken::Comma)) {
            ptokens.next();
        } else {
            break;
        }
    }

    Ok(names)
}

/// Parses `expr (, expr)*`.
pub fn parse_expression_list(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<Vec<FirePositionedExpression>, FireError> {
    let mut values = Vec::new();

    loop {
        match parse_expression(ptokens) {
            Ok(value) => values.push(value),
            Err(e) => return Err(e),
        }

        if matches!(ptokens.peek().map(|t| &t.value), Some(FireToken::Comma)) {
            ptokens.next();
        } else {
            break;
        }
    }

    Ok(values)
}

/// Values beyond the number of names are an error: functions return a single
/// value, so an extra value is never needed and is almost always a mistake.
pub fn check_value_count(
    name_count: usize,
    values: &Vec<FirePositionedExpression>,
) -> Result<(), FireError> {
    match values.get(name_count) {
        Some(extra) => Err(FireError::new_positioned_message(
            format!(
                "too many values: {} {} but {} values",
                name_count,
                if name_count == 1 { "name" } else { "names" },
                values.len()
            ),
            extra.position.clone(),
        )),
        None => Ok(()),
    }
}

pub fn parse_const_declaration(
    tokens: &mut FirePeekablePositionedToken,
) -> Result<FireDeclaration, FireError> {
    match tokens.peek().map(|t| &t.value) {
        Some(FireToken::Func) => {
            let statement = match parse_function_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Type) => {
            let statement = match parse_type_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Mod) => {
            let statement = match parse_module_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Oper) => {
            let statement = match parse_operation_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Identifier(_)) => {
            parse_const_variable_declaration(tokens).map(FireDeclaration::Var)
        }

        _ => Err(FireError::SyntaxError(
            "expected const declaration".to_string(),
        )),
    }
}

/// `const a [: T] (, b [: T])* = x (, y)*`: names without a value are nil constants.
fn parse_const_variable_declaration(
    tokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedVariablesDeclaration, FireError> {
    let position = match tokens.peek() {
        Some(token) => token.position.clone(),
        None => return Err(FireError::SyntaxError("expected const name".to_string())),
    };

    let names = match parse_variable_names(tokens, position.clone()) {
        Ok(names) => names,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_declaration_statement".to_string(),
            )));
        }
    };

    let last_position = match names.last() {
        Some(last) => last.name.position.clone(),
        None => position.clone(),
    };

    match tokens.next() {
        Some(token) => match &token.value {
            FireToken::Equals => {}
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected '=' in const declaration".to_string(),
                    token.position.clone(),
                ));
            }
        },
        None => {
            return Err(FireError::new_positioned_message(
                "expected '=' in const declaration".to_string(),
                last_position,
            ));
        }
    }

    let values = match parse_expression_list(tokens) {
        Ok(values) => values,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_declaration_statement".to_string(),
            )));
        }
    };

    match check_value_count(names.len(), &values) {
        Ok(()) => {}
        Err(e) => return Err(e),
    }

    Ok(FirePositioned {
        position,
        value: FireVariablesDeclaration {
            names,
            values,
            from_as: false,
        },
    })
}

pub fn parse_declaration_statement(
    tokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedStatement, FireError> {
    let position = match tokens.peek().map(|t| t.position.clone()) {
        Some(p) => p,
        None => return Err(FireError::SyntaxError("expected declaration".to_string())),
    };

    let declaration = match parse_binded_declaration(tokens) {
        Ok(v) => v,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_declaration_statement".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        value: FireStatement::Declaration(declaration),
        position,
    })
}

pub fn parse_mutable_declaration(
    tokens: &mut FirePeekablePositionedToken,
) -> Result<FireDeclaration, FireError> {
    match tokens.peek().map(|t| &t.value) {
        Some(FireToken::Var) => {
            let statement = match parse_variable_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Func) => {
            let statement = match parse_function_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Type) => {
            let statement = match parse_type_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Mod) => {
            let statement = match parse_module_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        Some(FireToken::Oper) => {
            let statement = match parse_operation_declaration_statement(tokens) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while parsing parse_declaration_statement".to_string(),
                    )));
                }
            };
            extract_declaration(statement)
        }

        _ => Err(FireError::SyntaxError(
            "expected mutable declaration".to_string(),
        )),
    }
}

fn extract_declaration(statement: FirePositionedStatement) -> Result<FireDeclaration, FireError> {
    match statement.value {
        FireStatement::Declaration(FireBinded::Mutable(declaration))
        | FireStatement::Declaration(FireBinded::Immutable(declaration)) => Ok(declaration),

        _ => Err(FireError::new_positioned_message(
            "expected declaration".to_string(),
            statement.position,
        )),
    }
}

pub fn parse_declaration_body(
    ptokens: &mut FirePeekablePositionedToken,
) -> Result<Vec<FireBindedDeclaration>, FireError> {
    let open_token = match ptokens.next() {
        Some(token) => token,
        None => {
            return Err(FireError::SyntaxError(
                "expected declaration body".to_string(),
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

    let mut declarations = Vec::new();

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
            FireToken::Var
            | FireToken::Const
            | FireToken::Func
            | FireToken::Type
            | FireToken::Mod
            | FireToken::Oper => {
                let statement = match parse_statement(ptokens) {
                    Ok(statement) => statement,
                    Err(e) => {
                        return Err(e.push(FireError::SyntaxError(
                            "failed while parsing parse_declaration_statement".to_string(),
                        )));
                    }
                };

                match statement.value {
                    FireStatement::Declaration(declaration) => {
                        declarations.push(declaration);
                    }
                    _ => {
                        return Err(FireError::new_positioned_message(
                            "module body only accepts declarations".to_string(),
                            statement.position,
                        ));
                    }
                }
            }
            _ => {
                return Err(FireError::new_positioned_message(
                    "module body only accepts declarations".to_string(),
                    token.position.clone(),
                ));
            }
        }
    }

    Ok(declarations)
}

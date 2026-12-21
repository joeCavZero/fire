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

    let name = match ptokens.next() {
        Some(t) => match &t.value {
            FireToken::Identifier(name) => FirePositioned {
                value: name.clone(),
                position: t.position.clone(),
            },
            _ => {
                return Err(FireError::new_positioned_message(
                    "expected variable name".to_string(),
                    t.position.clone(),
                ));
            }
        },
        None => {
            return Err(FireError::new_positioned_message(
                "expected variable name".to_string(),
                var_token.position.clone(),
            ));
        }
    };

    let mut type_hint = None;

    let has_colon = match ptokens.peek() {
        Some(t) => match &t.value {
            FireToken::Colon => true,
            _ => false,
        },
        None => false,
    };

    if has_colon {
        ptokens.next();

        match parse_type_expression(ptokens) {
            Ok(t) => {
                type_hint = Some(t);
            }
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_declaration_statement".to_string(),
                )));
            }
        }
    }

    let mut value = None;

    let has_equals = match ptokens.peek() {
        Some(t) => match &t.value {
            FireToken::Equals => true,
            _ => false,
        },
        None => false,
    };

    if has_equals {
        ptokens.next();

        match parse_expression(ptokens) {
            Ok(expr) => {
                value = Some(expr);
            }
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_declaration_statement".to_string(),
                )));
            }
        }
    }

    match consume_optional_semicolon(ptokens) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_declaration_statement".to_string(),
            )));
        }
    }

    let declaration = FireVariableDeclaration {
        name,
        type_hint,
        value,
    };

    let positioned_declaration = FirePositioned {
        value: declaration,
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

fn parse_const_variable_declaration(
    tokens: &mut FirePeekablePositionedToken,
) -> Result<FirePositionedVariableDeclaration, FireError> {
    let name_token = match tokens.next() {
        Some(t) => t,
        None => {
            return Err(FireError::SyntaxError("expected const name".to_string()));
        }
    };

    let name = match &name_token.value {
        FireToken::Identifier(name) => FirePositioned {
            value: name.clone(),
            position: name_token.position.clone(),
        },
        _ => {
            return Err(FireError::new_positioned_message(
                "expected const name".to_string(),
                name_token.position.clone(),
            ));
        }
    };

    let mut type_hint = None;

    if matches!(tokens.peek().map(|t| &t.value), Some(FireToken::Colon)) {
        tokens.next();
        match parse_type_expression(tokens) {
            Ok(v) => {
                type_hint = Some(v);
            }
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while parsing parse_declaration_statement".to_string(),
                )));
            }
        }
    }

    let equals_token = match tokens.next() {
        Some(t) => t,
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

    let value = match parse_expression(tokens) {
        Ok(v) => v,
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_declaration_statement".to_string(),
            )));
        }
    };

    Ok(FirePositioned {
        position: name.position.clone(),
        value: FireVariableDeclaration {
            name,
            type_hint,
            value: Some(value),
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

    match consume_optional_semicolon(tokens) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::SyntaxError(
                "failed while parsing parse_declaration_statement".to_string(),
            )));
        }
    }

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

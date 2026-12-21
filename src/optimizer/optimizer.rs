use crate::core::*;
use crate::parser::*;

use crate::optimizer::boolean_simplification;
use crate::optimizer::config::FireOptimizerConfig;
use crate::optimizer::constant_folding;
use crate::optimizer::constant_propagation;
use crate::optimizer::dead_code;
use crate::optimizer::empty_blocks;

pub fn optimize_ast(ast: FireAST, config: FireOptimizerConfig) -> Result<FireAST, FireError> {
    let mut constants = constant_propagation::FireConstantPropagationScope::new();

    match ast {
        FireAST::Program(declarations) => {
            let declarations = match optimize_declarations(declarations, &config, &mut constants) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while optimizing ast program".to_string(),
                    )));
                }
            };

            Ok(FireAST::Program(declarations))
        }

        FireAST::Script(statements) => {
            let statements = match optimize_statements(statements, &config, &mut constants) {
                Ok(v) => v,
                Err(e) => {
                    return Err(e.push(FireError::SyntaxError(
                        "failed while optimizing ast script".to_string(),
                    )));
                }
            };

            Ok(FireAST::Script(statements))
        }
    }
}

fn optimize_declarations(
    declarations: Vec<FireBindedDeclaration>,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<Vec<FireBindedDeclaration>, FireError> {
    let mut optimized = Vec::new();

    for declaration in declarations {
        let declaration = match optimize_binded_declaration(declaration, config, constants) {
            Ok(v) => v,
            Err(e) => {
                return Err(e.push(FireError::SyntaxError(
                    "failed while optimizing declarations".to_string(),
                )));
            }
        };

        match record_declaration_effects(&declaration, config, constants) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }

        optimized.push(declaration);
    }

    Ok(optimized)
}

fn optimize_binded_declaration(
    declaration: FireBindedDeclaration,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FireBindedDeclaration, FireError> {
    match declaration {
        FireBinded::Mutable(declaration) => {
            let declaration = match optimize_declaration(declaration, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireBinded::Mutable(declaration))
        }

        FireBinded::Immutable(declaration) => {
            let declaration = match optimize_declaration(declaration, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireBinded::Immutable(declaration))
        }
    }
}

fn optimize_declaration(
    declaration: FireDeclaration,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FireDeclaration, FireError> {
    match declaration {
        FireDeclaration::Var(declaration) => {
            let value = match declaration.value.value {
                Some(expression) => {
                    let expression = match optimize_expression(expression, config, constants) {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    };

                    Some(expression)
                }

                None => None,
            };

            Ok(FireDeclaration::Var(FirePositioned {
                position: declaration.position,
                value: FireVariableDeclaration {
                    name: declaration.value.name,
                    type_hint: declaration.value.type_hint,
                    value,
                },
            }))
        }

        FireDeclaration::As(declaration) => {
            let value = match optimize_expression(declaration.value.value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireDeclaration::As(FirePositioned {
                position: declaration.position,
                value: FireAsDeclaration {
                    name: declaration.value.name,
                    type_hint: declaration.value.type_hint,
                    value,
                },
            }))
        }

        FireDeclaration::Function(declaration) => {
            let body = match optimize_function_body(declaration.value.body, config) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireDeclaration::Function(FirePositioned {
                position: declaration.position,
                value: FireFunctionDeclaration {
                    name: declaration.value.name,
                    params: declaration.value.params,
                    return_type: declaration.value.return_type,
                    body,
                },
            }))
        }

        FireDeclaration::Type(declaration) => {
            let fields =
                match optimize_variable_declarations(declaration.value.fields, config, constants) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

            let functions =
                match optimize_function_declarations(declaration.value.functions, config) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

            Ok(FireDeclaration::Type(FirePositioned {
                position: declaration.position,
                value: FireTypeDeclaration {
                    name: declaration.value.name,
                    value: declaration.value.value,
                    supers: declaration.value.supers,
                    fields,
                    functions,
                },
            }))
        }

        FireDeclaration::Module(declaration) => {
            let mut module_constants = constant_propagation::FireConstantPropagationScope::new();

            let body = match optimize_declarations(
                declaration.value.body,
                config,
                &mut module_constants,
            ) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireDeclaration::Module(FirePositioned {
                position: declaration.position,
                value: FireModuleDeclaration {
                    name: declaration.value.name,
                    body,
                },
            }))
        }

        FireDeclaration::Operation(declaration) => {
            let body = match optimize_function_body(declaration.value.body, config) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireDeclaration::Operation(FirePositioned {
                position: declaration.position,
                value: FireOperationDeclaration {
                    name: declaration.value.name,
                    params: declaration.value.params,
                    return_type: declaration.value.return_type,
                    body,
                },
            }))
        }
    }
}

fn optimize_variable_declarations(
    declarations: Vec<FireBinded<FirePositionedVariableDeclaration>>,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<Vec<FireBinded<FirePositionedVariableDeclaration>>, FireError> {
    let mut optimized = Vec::new();

    for binded_declaration in declarations {
        let (declaration, immutable) = match binded_declaration {
            FireBinded::Mutable(declaration) => (declaration, false),
            FireBinded::Immutable(declaration) => (declaration, true),
        };
        let value = match declaration.value.value {
            Some(expression) => {
                let expression = match optimize_expression(expression, config, constants) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

                Some(expression)
            }

            None => None,
        };

        let declaration = FirePositioned {
            position: declaration.position,
            value: FireVariableDeclaration {
                name: declaration.value.name,
                type_hint: declaration.value.type_hint,
                value,
            },
        };
        optimized.push(if immutable {
            FireBinded::Immutable(declaration)
        } else {
            FireBinded::Mutable(declaration)
        });
    }

    Ok(optimized)
}

fn optimize_function_declarations(
    declarations: Vec<FireBinded<FirePositionedFunctionDeclaration>>,
    config: &FireOptimizerConfig,
) -> Result<Vec<FireBinded<FirePositionedFunctionDeclaration>>, FireError> {
    let mut optimized = Vec::new();

    for binded_declaration in declarations {
        let (declaration, immutable) = match binded_declaration {
            FireBinded::Mutable(declaration) => (declaration, false),
            FireBinded::Immutable(declaration) => (declaration, true),
        };
        let body = match optimize_function_body(declaration.value.body, config) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        let declaration = FirePositioned {
            position: declaration.position,
            value: FireFunctionDeclaration {
                name: declaration.value.name,
                params: declaration.value.params,
                return_type: declaration.value.return_type,
                body,
            },
        };
        optimized.push(if immutable {
            FireBinded::Immutable(declaration)
        } else {
            FireBinded::Mutable(declaration)
        });
    }

    Ok(optimized)
}

fn optimize_function_body(
    body: Vec<FirePositionedStatement>,
    config: &FireOptimizerConfig,
) -> Result<Vec<FirePositionedStatement>, FireError> {
    /*
        Conservador:
        função começa com escopo novo de propagação.
        Assim constante global não substitui parâmetro com mesmo nome.
    */
    let mut constants = constant_propagation::FireConstantPropagationScope::new();

    optimize_statements(body, config, &mut constants)
}

fn optimize_statements(
    statements: Vec<FirePositionedStatement>,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<Vec<FirePositionedStatement>, FireError> {
    let mut optimized = Vec::new();

    for statement in statements {
        let statement = match optimize_statement(statement, config, constants) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        match record_statement_effects(&statement, config, constants) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }

        let stops_flow = if config.dead_code {
            dead_code::statement_stops_flow(&statement)
        } else {
            false
        };

        optimized.push(statement);

        if stops_flow {
            break;
        }
    }

    if config.dead_code {
        optimized = match dead_code::remove_unreachable_statements(optimized) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    }

    if config.empty_blocks {
        optimized = match empty_blocks::remove_empty_block_statements(optimized) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    }

    Ok(optimized)
}

fn optimize_statement(
    statement: FirePositionedStatement,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FirePositionedStatement, FireError> {
    let position = statement.position.clone();

    let value = match statement.value {
        FireStatement::Block(statements) => {
            let mut block_constants = constants.clone();
            block_constants.push_frame();

            let statements = match optimize_statements(statements, config, &mut block_constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireStatement::Block(statements)
        }

        FireStatement::Declaration(declaration) => {
            let declaration = match optimize_binded_declaration(declaration, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireStatement::Declaration(declaration)
        }

        FireStatement::Return(value) => {
            let value = match value {
                Some(expression) => {
                    let expression = match optimize_expression(expression, config, constants) {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    };

                    Some(expression)
                }

                None => None,
            };

            FireStatement::Return(value)
        }

        FireStatement::If(statement) => {
            let condition = match optimize_expression(statement.condition, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let mut then_constants = constants.clone();
            then_constants.push_frame();

            let then_branch =
                match optimize_statements(statement.then_branch, config, &mut then_constants) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

            let else_branch = match statement.else_branch {
                Some(statements) => {
                    let mut else_constants = constants.clone();
                    else_constants.push_frame();

                    let statements =
                        match optimize_statements(statements, config, &mut else_constants) {
                            Ok(v) => v,
                            Err(e) => return Err(e),
                        };

                    Some(statements)
                }

                None => None,
            };

            let else_branch = if config.empty_blocks {
                match empty_blocks::empty_statements_to_none(else_branch) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                }
            } else {
                else_branch
            };

            FireStatement::If(FireIfStatement {
                condition,
                then_branch,
                else_branch,
            })
        }

        FireStatement::Match(statement) => {
            let value = match optimize_expression(statement.value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let mut arms = Vec::new();

            for arm in statement.arms {
                let pattern = match optimize_expression(arm.pattern, config, constants) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

                let mut arm_constants = constants.clone();
                arm_constants.push_frame();

                let body = match optimize_statements(arm.body, config, &mut arm_constants) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

                arms.push(FireMatchArm { pattern, body });
            }

            let elsing = match statement.elsing {
                Some(statements) => {
                    let mut else_constants = constants.clone();
                    else_constants.push_frame();

                    let statements =
                        match optimize_statements(statements, config, &mut else_constants) {
                            Ok(v) => v,
                            Err(e) => return Err(e),
                        };

                    Some(statements)
                }

                None => None,
            };

            let elsing = if config.empty_blocks {
                match empty_blocks::empty_statements_to_none(elsing) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                }
            } else {
                elsing
            };

            FireStatement::Match(FireMatchStatement {
                value,
                arms,
                elsing,
            })
        }

        FireStatement::While(statement) => {
            let condition = match optimize_expression(statement.condition, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let mut body_constants = constants.clone();
            body_constants.push_frame();

            let body = match optimize_statements(statement.body, config, &mut body_constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireStatement::While(FireWhileStatement { condition, body })
        }

        FireStatement::For(statement) => {
            let mut for_constants = constants.clone();
            for_constants.push_frame();

            let initializer = match statement.initializer {
                Some(statement) => {
                    let statement = match optimize_statement(*statement, config, &mut for_constants)
                    {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    };

                    match record_statement_effects(&statement, config, &mut for_constants) {
                        Ok(()) => {}
                        Err(e) => return Err(e),
                    }

                    Some(Box::new(statement))
                }

                None => None,
            };

            let condition = match statement.condition {
                Some(expression) => {
                    let expression =
                        match optimize_expression(expression, config, &mut for_constants) {
                            Ok(v) => v,
                            Err(e) => return Err(e),
                        };

                    Some(expression)
                }

                None => None,
            };

            let increment = match statement.increment {
                Some(statement) => {
                    let statement = match optimize_statement(*statement, config, &mut for_constants)
                    {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    };

                    Some(Box::new(statement))
                }

                None => None,
            };

            let mut body_constants = for_constants.clone();
            body_constants.push_frame();

            let body = match optimize_statements(statement.body, config, &mut body_constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireStatement::For(FireForStatement {
                initializer,
                condition,
                increment,
                body,
            })
        }

        FireStatement::Loop(statements) => {
            let mut loop_constants = constants.clone();
            loop_constants.push_frame();

            let statements = match optimize_statements(statements, config, &mut loop_constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireStatement::Loop(statements)
        }

        FireStatement::Assign(assignment) => {
            let assignment = match optimize_assignment(assignment, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireStatement::Assign(assignment)
        }

        FireStatement::Expression(expression) => {
            let expression = match optimize_expression(expression, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireStatement::Expression(expression)
        }

        FireStatement::Break => FireStatement::Break,
        FireStatement::Continue => FireStatement::Continue,
    };

    Ok(FirePositioned { position, value })
}

fn optimize_assignment(
    assignment: FireAssignStatement,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FireAssignStatement, FireError> {
    match assignment {
        FireAssignStatement::Assign { target, value } => {
            let target = match optimize_assignment_target(target, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let value = match optimize_expression(value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireAssignStatement::Assign { target, value })
        }

        FireAssignStatement::AddAssign { target, value } => {
            let target = match optimize_assignment_target(target, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let value = match optimize_expression(value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireAssignStatement::AddAssign { target, value })
        }

        FireAssignStatement::SubtractAssign { target, value } => {
            let target = match optimize_assignment_target(target, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let value = match optimize_expression(value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireAssignStatement::SubtractAssign { target, value })
        }

        FireAssignStatement::MultiplyAssign { target, value } => {
            let target = match optimize_assignment_target(target, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let value = match optimize_expression(value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireAssignStatement::MultiplyAssign { target, value })
        }

        FireAssignStatement::DivideAssign { target, value } => {
            let target = match optimize_assignment_target(target, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let value = match optimize_expression(value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireAssignStatement::DivideAssign { target, value })
        }

        FireAssignStatement::PowerAssign { target, value } => {
            let target = match optimize_assignment_target(target, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let value = match optimize_expression(value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireAssignStatement::PowerAssign { target, value })
        }

        FireAssignStatement::RemainderAssign { target, value } => {
            let target = match optimize_assignment_target(target, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let value = match optimize_expression(value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FireAssignStatement::RemainderAssign { target, value })
        }
    }
}

fn optimize_assignment_target(
    target: FirePositionedExpression,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FirePositionedExpression, FireError> {
    let position = target.position.clone();

    match target.value {
        FireExpression::Identifier(name) => {
            /*
                Importante:
                não roda constant propagation no identificador raiz do target.
                Senão `x = 2` poderia virar `10 = 2`.
            */
            Ok(FirePositioned {
                position,
                value: FireExpression::Identifier(name),
            })
        }

        FireExpression::AttributeAccess(access) => {
            let object = match optimize_expression(*access.object, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FirePositioned {
                position,
                value: FireExpression::AttributeAccess(FireAttributeAccessExpression {
                    object: Box::new(object),
                    name: access.name,
                }),
            })
        }

        FireExpression::MemberAccess(access) => {
            let object = match optimize_expression(*access.object, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FirePositioned {
                position,
                value: FireExpression::MemberAccess(FireMemberAccessExpression {
                    object: Box::new(object),
                    name: access.name,
                }),
            })
        }

        FireExpression::Index(index) => {
            let object = match optimize_expression(*index.object, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let index_value = match optimize_expression(*index.index, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            Ok(FirePositioned {
                position,
                value: FireExpression::Index(FireIndexExpression {
                    object: Box::new(object),
                    index: Box::new(index_value),
                }),
            })
        }

        value => Ok(FirePositioned { position, value }),
    }
}

fn optimize_expression(
    expression: FirePositionedExpression,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FirePositionedExpression, FireError> {
    let position = expression.position.clone();

    let expression = match expression.value {
        FireExpression::Literal(literal) => {
            let literal = match optimize_literal(literal, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::Literal(literal),
            }
        }

        FireExpression::Identifier(name) => FirePositioned {
            position,
            value: FireExpression::Identifier(name),
        },

        FireExpression::Type(type_expression) => {
            /*
                Conservador:
                não otimiza dentro de type expression agora.
                Isso evita trocar nome de tipo por constante sem querer.
            */
            FirePositioned {
                position,
                value: FireExpression::Type(type_expression),
            }
        }

        FireExpression::Unary { operator, value } => {
            let value = match optimize_expression(*value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::Unary {
                    operator,
                    value: Box::new(value),
                },
            }
        }

        FireExpression::Binary {
            left,
            operator,
            right,
        } => {
            let left = match optimize_expression(*left, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let right = match optimize_expression(*right, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::Binary {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                },
            }
        }

        FireExpression::FuncCall(call) => {
            let function = match optimize_expression(*call.function, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let args = match optimize_call_args(call.args, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::FuncCall(FireFuncCallExpression {
                    function: Box::new(function),
                    args,
                }),
            }
        }

        FireExpression::MethodCall(call) => {
            let object = match optimize_expression(*call.object, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let args = match optimize_call_args(call.args, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::MethodCall(FireMethodCallExpression {
                    object: Box::new(object),
                    method: call.method,
                    args,
                }),
            }
        }

        FireExpression::AttributeAccess(access) => {
            let object = match optimize_expression(*access.object, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::AttributeAccess(FireAttributeAccessExpression {
                    object: Box::new(object),
                    name: access.name,
                }),
            }
        }

        FireExpression::MemberAccess(access) => {
            let object = match optimize_expression(*access.object, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::MemberAccess(FireMemberAccessExpression {
                    object: Box::new(object),
                    name: access.name,
                }),
            }
        }

        FireExpression::Index(index) => {
            let object = match optimize_expression(*index.object, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let index_value = match optimize_expression(*index.index, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::Index(FireIndexExpression {
                    object: Box::new(object),
                    index: Box::new(index_value),
                }),
            }
        }

        FireExpression::ObjectConstruction(construction) => {
            let object_type =
                match optimize_expression(*construction.object_type, config, constants) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

            let fields = match optimize_object_fields(construction.fields, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::ObjectConstruction(FireObjectConstructionExpression {
                    object_type: Box::new(object_type),
                    fields,
                }),
            }
        }

        FireExpression::OperationCall {
            left,
            operation,
            right,
        } => {
            let left = match optimize_expression(*left, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let operation = match optimize_expression(*operation, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let right = match optimize_expression(*right, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FirePositioned {
                position,
                value: FireExpression::OperationCall {
                    left: Box::new(left),
                    operation: Box::new(operation),
                    right: Box::new(right),
                },
            }
        }

        FireExpression::Try { value, elsing } => {
            let value = match optimize_expression(*value, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            let elsing = match elsing {
                Some(expression) => {
                    let expression = match optimize_expression(*expression, config, constants) {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    };

                    Some(Box::new(expression))
                }

                None => None,
            };

            FirePositioned {
                position,
                value: FireExpression::Try {
                    value: Box::new(value),
                    elsing,
                },
            }
        }
    };

    apply_expression_passes(expression, config, constants)
}

fn apply_expression_passes(
    expression: FirePositionedExpression,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FirePositionedExpression, FireError> {
    let mut expression = expression;

    if config.constant_propagation {
        expression = match constants.replace_identifier(expression) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    }

    if config.boolean_simplification {
        expression = match boolean_simplification::simplify_expression(expression) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    }

    if config.constant_folding {
        expression = match constant_folding::fold_expression(expression) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    }

    if config.boolean_simplification {
        expression = match boolean_simplification::simplify_expression(expression) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
    }

    Ok(expression)
}

fn optimize_call_args(
    args: Vec<FirePositionedFunctionCallArg>,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<Vec<FirePositionedFunctionCallArg>, FireError> {
    let mut optimized = Vec::new();

    for arg in args {
        let expression = match optimize_expression(arg.value.expression, config, constants) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        optimized.push(FirePositioned {
            position: arg.position,
            value: FireFunctionCallArg {
                expression,
                variadic: arg.value.variadic,
            },
        });
    }

    Ok(optimized)
}

fn optimize_object_fields(
    fields: Vec<FireObjectFieldLiteral>,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<Vec<FireObjectFieldLiteral>, FireError> {
    let mut optimized = Vec::new();

    for field in fields {
        let value = match optimize_expression(field.value, config, constants) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        optimized.push(FireObjectFieldLiteral {
            name: field.name,
            value,
        });
    }

    Ok(optimized)
}

fn optimize_literal(
    literal: FirePositionedLiteral,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<FirePositionedLiteral, FireError> {
    let position = literal.position.clone();

    let value = match literal.value {
        FireLiteral::Vector(values) => {
            let values = match optimize_expressions(values, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireLiteral::Vector(values)
        }

        FireLiteral::Object(fields) => {
            let fields = match optimize_object_fields(fields, config, constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireLiteral::Object(fields)
        }

        FireLiteral::Function(function) => {
            let body = match optimize_function_body(function.body, config) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireLiteral::Function(FireFunctionLiteral {
                params: function.params,
                return_type: function.return_type,
                body,
            })
        }

        FireLiteral::Module(module) => {
            let mut module_constants = constant_propagation::FireConstantPropagationScope::new();

            let body = match optimize_declarations(module.body, config, &mut module_constants) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireLiteral::Module(FireModuleLiteral { body })
        }

        FireLiteral::Operation(operation) => {
            let body = match optimize_function_body(operation.body, config) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireLiteral::Operation(FireOperationLiteral {
                params: operation.params,
                return_type: operation.return_type,
                body,
            })
        }

        FireLiteral::Type(type_literal) => {
            let fields =
                match optimize_variable_declarations(type_literal.fields, config, constants) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };

            let functions = match optimize_function_declarations(type_literal.functions, config) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            FireLiteral::Type(FireTypeLiteral {
                supers: type_literal.supers,
                fields,
                functions,
            })
        }

        FireLiteral::Nil => FireLiteral::Nil,
        FireLiteral::Int(v) => FireLiteral::Int(v),
        FireLiteral::Uint(v) => FireLiteral::Uint(v),
        FireLiteral::Byte(v) => FireLiteral::Byte(v),
        FireLiteral::Float32(v) => FireLiteral::Float32(v),
        FireLiteral::Float64(v) => FireLiteral::Float64(v),
        FireLiteral::Bool(v) => FireLiteral::Bool(v),
        FireLiteral::String(v) => FireLiteral::String(v),
    };

    Ok(FirePositioned { position, value })
}

fn optimize_expressions(
    expressions: Vec<FirePositionedExpression>,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<Vec<FirePositionedExpression>, FireError> {
    let mut optimized = Vec::new();

    for expression in expressions {
        let expression = match optimize_expression(expression, config, constants) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        optimized.push(expression);
    }

    Ok(optimized)
}

fn record_statement_effects(
    statement: &FirePositionedStatement,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<(), FireError> {
    if !config.constant_propagation {
        return Ok(());
    }

    match &statement.value {
        FireStatement::Declaration(declaration) => {
            match constants.record_binded_declaration(declaration) {
                Ok(()) => Ok(()),
                Err(e) => Err(e),
            }
        }

        FireStatement::Assign(assignment) => match constants.record_assignment(assignment) {
            Ok(()) => Ok(()),
            Err(e) => Err(e),
        },

        _ => Ok(()),
    }
}

fn record_declaration_effects(
    declaration: &FireBindedDeclaration,
    config: &FireOptimizerConfig,
    constants: &mut constant_propagation::FireConstantPropagationScope,
) -> Result<(), FireError> {
    if !config.constant_propagation {
        return Ok(());
    }

    match constants.record_binded_declaration(declaration) {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

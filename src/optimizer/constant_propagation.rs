use std::collections::HashMap;

use crate::core::*;
use crate::parser::*;

#[derive(Debug, Clone)]
enum FireConstantPropagationEntry {
    Value(FirePositionedExpression),
    Blocked,
}

#[derive(Debug, Clone)]
pub struct FireConstantPropagationScope {
    frames: Vec<HashMap<String, FireConstantPropagationEntry>>,
}

impl FireConstantPropagationScope {
    pub fn new() -> Self {
        Self {
            frames: vec![HashMap::new()],
        }
    }

    pub fn push_frame(&mut self) {
        self.frames.push(HashMap::new());
    }

    pub fn pop_frame(&mut self) -> Result<(), FireError> {
        if self.frames.len() <= 1 {
            return Err(FireError::SyntaxError(
                "cannot pop root constant propagation scope".to_string(),
            ));
        }

        match self.frames.pop() {
            Some(_) => Ok(()),
            None => Err(FireError::SyntaxError(
                "cannot pop empty constant propagation scope".to_string(),
            )),
        }
    }

    pub fn record_binded_declaration(
        &mut self,
        declaration: &FireBindedDeclaration,
    ) -> Result<(), FireError> {
        match declaration {
            FireBinded::Immutable(declaration) => self.record_immutable_declaration(declaration),

            FireBinded::Mutable(declaration) => self.record_mutable_declaration(declaration),
        }
    }

    /// Marks `name` as not constant in the current frame (it shadows outer
    /// constants of the same name).
    pub fn block_name(&mut self, name: String) -> Result<(), FireError> {
        self.block_current_name(name)
    }

    pub fn record_assignment(&mut self, assignment: &FireAssignStatement) -> Result<(), FireError> {
        for target in &assignment.targets {
            match self.record_assignment_target(target) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }

    pub fn replace_identifier(
        &self,
        expression: FirePositionedExpression,
    ) -> Result<FirePositionedExpression, FireError> {
        let position = expression.position.clone();

        let name = match expression.value {
            FireExpression::Identifier(name) => name,
            value => {
                return Ok(FirePositioned { position, value });
            }
        };

        let value = match self.lookup(&name.value) {
            Some(value) => value,
            None => {
                return Ok(FirePositioned {
                    position,
                    value: FireExpression::Identifier(name),
                });
            }
        };

        match clone_literal_expression_at_position(value, position) {
            Some(expression) => Ok(expression),
            None => Ok(FirePositioned {
                position: name.position.clone(),
                value: FireExpression::Identifier(name),
            }),
        }
    }

    fn record_immutable_declaration(
        &mut self,
        declaration: &FireDeclaration,
    ) -> Result<(), FireError> {
        match declaration {
            FireDeclaration::Var(declaration) => {
                // Values were optimized against the bindings in place before the
                // declaration, so recording every name afterwards is correct.
                for (index, name) in declaration.value.names.iter().enumerate() {
                    let name = name.name.value.clone();

                    let result = match declaration.value.value_at(index) {
                        Some(expression) if can_propagate_expression(expression) => {
                            self.set_current_value(name, expression.clone())
                        }
                        _ => self.block_current_name(name),
                    };

                    match result {
                        Ok(()) => {}
                        Err(e) => return Err(e),
                    }
                }

                Ok(())
            }

            FireDeclaration::Function(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }

            FireDeclaration::Type(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }

            FireDeclaration::Module(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }

            FireDeclaration::Operation(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }
        }
    }

    fn record_mutable_declaration(
        &mut self,
        declaration: &FireDeclaration,
    ) -> Result<(), FireError> {
        match declaration {
            FireDeclaration::Var(declaration) => {
                for name in &declaration.value.names {
                    match self.block_current_name(name.name.value.clone()) {
                        Ok(()) => {}
                        Err(e) => return Err(e),
                    }
                }

                Ok(())
            }

            FireDeclaration::Function(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }

            FireDeclaration::Type(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }

            FireDeclaration::Module(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }

            FireDeclaration::Operation(declaration) => {
                self.block_current_name(declaration.value.name.value.clone())
            }
        }
    }

    fn record_assignment_target(
        &mut self,
        target: &FirePositionedExpression,
    ) -> Result<(), FireError> {
        match &target.value {
            FireExpression::Identifier(name) => self.block_name_in_all_frames(name.value.clone()),

            /*
                Conservador:
                a[0] = ...
                obj.name = ...
                mod:name = ...

                Não sabemos qual símbolo isso pode afetar por alias/referência.
                Por enquanto não tentamos invalidar nada aqui.
            */
            FireExpression::AttributeAccess(_)
            | FireExpression::MemberAccess(_)
            | FireExpression::Index(_) => Ok(()),

            _ => Ok(()),
        }
    }

    fn set_current_value(
        &mut self,
        name: String,
        value: FirePositionedExpression,
    ) -> Result<(), FireError> {
        let frame = match self.frames.last_mut() {
            Some(frame) => frame,
            None => {
                return Err(FireError::SyntaxError(
                    "missing constant propagation scope".to_string(),
                ));
            }
        };

        frame.insert(name, FireConstantPropagationEntry::Value(value));
        Ok(())
    }

    fn block_current_name(&mut self, name: String) -> Result<(), FireError> {
        let frame = match self.frames.last_mut() {
            Some(frame) => frame,
            None => {
                return Err(FireError::SyntaxError(
                    "missing constant propagation scope".to_string(),
                ));
            }
        };

        frame.insert(name, FireConstantPropagationEntry::Blocked);
        Ok(())
    }

    fn block_name_in_all_frames(&mut self, name: String) -> Result<(), FireError> {
        if self.frames.is_empty() {
            return Err(FireError::SyntaxError(
                "missing constant propagation scope".to_string(),
            ));
        }

        for frame in &mut self.frames {
            frame.insert(name.clone(), FireConstantPropagationEntry::Blocked);
        }

        Ok(())
    }

    fn lookup(&self, name: &String) -> Option<FirePositionedExpression> {
        for frame in self.frames.iter().rev() {
            match frame.get(name) {
                Some(FireConstantPropagationEntry::Value(value)) => {
                    return Some(value.clone());
                }

                Some(FireConstantPropagationEntry::Blocked) => {
                    return None;
                }

                None => {}
            }
        }

        None
    }
}

pub fn can_propagate_expression(expression: &FirePositionedExpression) -> bool {
    match &expression.value {
        FireExpression::Literal(literal) => can_propagate_literal(&literal.value),

        _ => false,
    }
}

pub fn can_propagate_literal(literal: &FireLiteral) -> bool {
    match literal {
        FireLiteral::Nil => true,

        FireLiteral::Int(_) => true,
        FireLiteral::Uint(_) => true,
        FireLiteral::Byte(_) => true,

        FireLiteral::Float32(_) => true,
        FireLiteral::Float64(_) => true,

        FireLiteral::Bool(_) => true,

        // A string is a value that can change in place (`s[0] = "x"`) and that
        // names share: each use of the name must reach the same one.
        FireLiteral::String(_) => false,

        FireLiteral::Type(_) => false,
        FireLiteral::Function(_) => false,
        FireLiteral::Module(_) => false,
        FireLiteral::Vector(_) => false,
        FireLiteral::Operation(_) => false,
        FireLiteral::Map(_) => false,
    }
}

fn clone_literal_expression_at_position(
    expression: FirePositionedExpression,
    position: FirePosition,
) -> Option<FirePositionedExpression> {
    let literal = match expression.value {
        FireExpression::Literal(literal) => literal.value,
        _ => return None,
    };

    if !can_propagate_literal(&literal) {
        return None;
    }

    Some(FirePositioned {
        position: position.clone(),
        value: FireExpression::Literal(FirePositioned {
            position,
            value: literal,
        }),
    })
}

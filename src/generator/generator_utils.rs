use std::collections::HashMap;

use crate::core::*;
pub use crate::generator::generate::*;

use crate::parser::*;

pub struct FireGeneratorContext {
    pub bytecode: Vec<FireInstruction>,
    pub positions: Vec<FirePosition>,
    pub consts: Vec<FireValue>,

    globals: HashMap<FireNamePoolPtr, FireBindedHeapPtr>,
    using_globals: HashMap<FireNamePoolPtr, FireBindedHeapPtr>,

    scopes: Vec<HashMap<String, usize>>,
    scope_starts: Vec<usize>,
    next_local: usize,
    allocated_locals: usize,
    frame_prefix_locals: usize,
    loops: Vec<FireLoopContext>,
}
pub struct FireLoopContext {
    break_jumps: Vec<usize>,
    continue_jumps: Vec<usize>,
    continue_target: Option<usize>,
}

impl FireGeneratorContext {
    pub fn new() -> Self {
        Self {
            bytecode: Vec::new(),
            positions: Vec::new(),
            consts: Vec::new(),

            globals: HashMap::new(),
            using_globals: HashMap::new(),

            scopes: vec![HashMap::new()],
            scope_starts: vec![0],
            next_local: 0,
            allocated_locals: 0,
            frame_prefix_locals: 0,
            loops: Vec::new(),
        }
    }

    pub fn new_child_context(&self) -> Self {
        Self {
            bytecode: Vec::new(),
            positions: Vec::new(),
            consts: Vec::new(),

            globals: self.globals.clone(),
            using_globals: self.using_globals.clone(),

            scopes: vec![HashMap::new()],
            scope_starts: vec![0],
            next_local: 0,
            allocated_locals: 0,
            frame_prefix_locals: 0,
            loops: Vec::new(),
        }
    }

    pub fn push_positioned_instruction(&mut self, instr: FireInstruction, pos: FirePosition) {
        debug_assert_eq!(self.bytecode.len(), self.positions.len());
        self.bytecode.push(instr);
        self.positions.push(pos);
        debug_assert_eq!(self.bytecode.len(), self.positions.len());
    }

    pub fn into_globals(self) -> HashMap<FireNamePoolPtr, FireBindedHeapPtr> {
        self.globals
    }

    pub fn globals(&self) -> &HashMap<FireNamePoolPtr, FireBindedHeapPtr> {
        &self.globals
    }

    pub fn insert_global(&mut self, name: FireNamePoolPtr, value: FireBindedHeapPtr) {
        self.globals.insert(name, value);
    }

    pub fn use_global(&mut self, name: FireNamePoolPtr, value: FireBindedHeapPtr) {
        self.using_globals.insert(name, value);
    }

    pub fn use_globals(
        &mut self,
        env: &mut FireEnv,
        globals: HashMap<FireNamePoolPtr, FireBindedHeapPtr>,
    ) {
        for (name, value) in globals {
            self.using_globals.insert(name, value.clone());
            env.pinned_mut().insert(*value.value());
        }
    }

    pub fn get_global(&self, name: FireNamePoolPtr) -> Option<&FireBindedHeapPtr> {
        match self.globals.get(&name) {
            Some(value) => Some(value),
            None => self.using_globals.get(&name),
        }
    }

    pub fn get_own_global(&self, name: FireNamePoolPtr) -> Option<&FireBindedHeapPtr> {
        self.globals.get(&name)
    }

    pub fn push_const_and_const_instruction(
        &mut self,
        env: &mut FireEnv,
        value: FireValue,
        pos: FirePosition,
    ) {
        if let FireValue::Box(FireBox::String(s)) = value {
            let name_ptr = env.ensure_pooled_name_ptr(s);
            self.push_positioned_instruction(FireInstruction::PushString(name_ptr), pos);
            return;
        }

        let mut const_index = None;

        for index in 0..self.consts.len() {
            let existing = match self.consts.get(index) {
                Some(existing) => existing,
                None => break,
            };

            if constant_values_equal(existing, &value) {
                const_index = Some(index);
                break;
            }
        }

        let const_index = match const_index {
            Some(const_index) => const_index,
            None => {
                let const_index = self.consts.len();
                self.consts.push(value);
                const_index
            }
        };

        self.push_positioned_instruction(FireInstruction::PushConst(const_index), pos);
    }

    pub fn create_local(&mut self, name: String) -> usize {
        let local = self.next_local;
        self.next_local += 1;
        self.mark_local_allocated(local);

        match self.scopes.last_mut() {
            Some(scope) => {
                scope.insert(name, local);
            }
            None => {
                let mut scope = HashMap::new();
                scope.insert(name, local);
                self.scopes.push(scope);
            }
        }

        local
    }

    pub fn create_temporary_local(&mut self) -> usize {
        let local = self.next_local;
        self.next_local += 1;
        local
    }

    pub fn mark_frame_prefix_locals(&mut self) {
        self.frame_prefix_locals = self.next_local;
    }

    pub fn is_local_allocated(&self, local: usize) -> bool {
        local < self.allocated_locals
    }

    pub fn mark_local_allocated(&mut self, local: usize) {
        if local >= self.allocated_locals {
            self.allocated_locals = local + 1;
        }
    }

    pub fn prepend_frame_local_reserves(&mut self, pos: FirePosition) {
        if self.allocated_locals <= self.frame_prefix_locals {
            return;
        }

        let reserve_count = self.allocated_locals - self.frame_prefix_locals;
        let mut bytecode = Vec::new();
        let mut positions = Vec::new();

        for local in self.frame_prefix_locals..self.allocated_locals {
            bytecode.push(FireInstruction::ReserveLocal(local));
            positions.push(pos.clone());
        }

        for instruction in &self.bytecode {
            let instruction = match instruction {
                FireInstruction::Jump(target) => FireInstruction::Jump(target + reserve_count),
                FireInstruction::JumpIfTrue(target) => {
                    FireInstruction::JumpIfTrue(target + reserve_count)
                }
                FireInstruction::JumpIfFalse(target) => {
                    FireInstruction::JumpIfFalse(target + reserve_count)
                }
                _ => instruction.clone(),
            };

            bytecode.push(instruction);
        }

        for position in &self.positions {
            positions.push(position.clone());
        }

        self.bytecode = bytecode;
        self.positions = positions;
    }

    pub fn insert_local(&mut self, name: String, local: usize) {
        match self.scopes.last_mut() {
            Some(scope) => {
                scope.insert(name, local);
            }
            None => {
                let mut scope = HashMap::new();
                scope.insert(name, local);
                self.scopes.push(scope);
            }
        }
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
        self.scope_starts.push(self.next_local);
    }

    pub fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();

            match self.scope_starts.pop() {
                Some(start) => {
                    self.next_local = start;
                }
                None => {}
            }
        }
    }

    pub fn get_local(&self, name: &str) -> Option<usize> {
        let mut index = self.scopes.len();

        while index > 0 {
            index -= 1;

            let scope = match self.scopes.get(index) {
                Some(scope) => scope,
                None => continue,
            };

            match scope.get(name) {
                Some(local) => return Some(*local),
                None => {}
            }
        }

        None
    }

    pub fn emit_jump(&mut self, pos: FirePosition) -> usize {
        let instruction_index = self.bytecode.len();
        self.push_positioned_instruction(FireInstruction::Jump(0), pos);
        instruction_index
    }

    pub fn emit_jump_if_false(&mut self, pos: FirePosition) -> usize {
        let instruction_index = self.bytecode.len();
        self.push_positioned_instruction(FireInstruction::JumpIfFalse(0), pos);
        instruction_index
    }

    pub fn patch_jump(&mut self, instruction_index: usize, target: usize) {
        let instruction = match self.bytecode.get_mut(instruction_index) {
            Some(instruction) => instruction,
            None => return,
        };

        match instruction {
            FireInstruction::Jump(destination)
            | FireInstruction::JumpIfTrue(destination)
            | FireInstruction::JumpIfFalse(destination) => {
                *destination = target;
            }
            _ => {}
        }
    }

    pub fn push_loop(&mut self, continue_target: Option<usize>) {
        self.loops.push(FireLoopContext {
            break_jumps: Vec::new(),
            continue_jumps: Vec::new(),
            continue_target,
        });
    }

    pub fn pop_loop(&mut self) -> Option<FireLoopContext> {
        self.loops.pop()
    }

    pub fn emit_break(&mut self, pos: FirePosition) -> bool {
        if self.loops.is_empty() {
            return false;
        }

        let jump = self.emit_jump(pos);

        match self.loops.last_mut() {
            Some(loop_context) => {
                loop_context.break_jumps.push(jump);
                true
            }
            None => false,
        }
    }

    pub fn emit_continue(&mut self, pos: FirePosition) -> bool {
        if self.loops.is_empty() {
            return false;
        }

        let jump = self.emit_jump(pos);

        match self.loops.last_mut() {
            Some(loop_context) => {
                loop_context.continue_jumps.push(jump);
                true
            }
            None => false,
        }
    }

    pub fn patch_loop(
        &mut self,
        loop_context: FireLoopContext,
        break_target: usize,
        fallback_continue_target: usize,
    ) {
        for jump in loop_context.break_jumps {
            self.patch_jump(jump, break_target);
        }

        let continue_target = match loop_context.continue_target {
            Some(target) => target,
            None => fallback_continue_target,
        };

        for jump in loop_context.continue_jumps {
            self.patch_jump(jump, continue_target);
        }
    }
}

fn constant_values_equal(left: &FireValue, right: &FireValue) -> bool {
    match (left, right) {
        (FireValue::Cell(left), FireValue::Cell(right)) => constant_cells_equal(left, right),
        (FireValue::Box(left), FireValue::Box(right)) => left.equals(right),
        _ => false,
    }
}

fn constant_cells_equal(left: &FireCell, right: &FireCell) -> bool {
    match (left, right) {
        (FireCell::Nil, FireCell::Nil) => true,
        (FireCell::Int(left), FireCell::Int(right)) => left == right,
        (FireCell::Uint(left), FireCell::Uint(right)) => left == right,
        (FireCell::Float32(left), FireCell::Float32(right)) => left == right,
        (FireCell::Float64(left), FireCell::Float64(right)) => left == right,
        (FireCell::Byte(left), FireCell::Byte(right)) => left == right,
        (FireCell::Bool(left), FireCell::Bool(right)) => left == right,
        (FireCell::Reference(left), FireCell::Reference(right)) => left == right,
        _ => false,
    }
}

pub fn generate_identifier(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    identifier: &FirePositioned<String>,
) -> Result<(), FireError> {
    match context.get_local(&identifier.value) {
        Some(local) => {
            context.push_positioned_instruction(
                FireInstruction::PushLocal(local),
                identifier.position.clone(),
            );
            return Ok(());
        }

        None => {}
    }

    let name_ptr = env.ensure_pooled_name_ptr(identifier.value.clone());

    match context.get_global(name_ptr).cloned() {
        Some(value) => {
            context.push_positioned_instruction(
                FireInstruction::PushHeap(*value.value()),
                identifier.position.clone(),
            );

            match &value {
                FireBinded::Immutable(_) => {
                    context.push_positioned_instruction(
                        FireInstruction::MakeImmutable,
                        identifier.position.clone(),
                    );
                }

                FireBinded::Mutable(_) => {}
            }

            Ok(())
        }

        None => Err(FireError::new_positioned_message(
            format!("unknown value '{}'", identifier.value),
            identifier.position.clone(),
        )),
    }
}

pub fn declaration_position(declaration: &FireDeclaration) -> FirePosition {
    match declaration {
        FireDeclaration::Var(declaration) => declaration.position.clone(),
        FireDeclaration::As(declaration) => declaration.position.clone(),
        FireDeclaration::Function(declaration) => declaration.position.clone(),
        FireDeclaration::Type(declaration) => declaration.position.clone(),
        FireDeclaration::Module(declaration) => declaration.position.clone(),
        FireDeclaration::Operation(declaration) => declaration.position.clone(),
    }
}

pub fn generate_local_variable(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    variable: &FirePositionedVariableDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    match &variable.value.value {
        Some(value) => match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        },

        None => {
            if immutable {
                return Err(FireError::new_positioned_message(
                    "const declaration must have an initializer".to_string(),
                    variable.position.clone(),
                ));
            }

            context.push_const_and_const_instruction(
                env,
                FireValue::Cell(FireCell::Nil),
                variable.position.clone(),
            );
        }
    }

    generate_make_immutable_if_needed(context, immutable, variable.position.clone());

    let local = context.create_local(variable.value.name.value.clone());
    context.push_positioned_instruction(
        FireInstruction::StoreLocal(local),
        variable.position.clone(),
    );

    Ok(())
}

pub fn generate_local_as_declaration(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedAsDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    match generate_expression(env, context, &declaration.value.value) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    }
    generate_make_immutable_if_needed(context, immutable, declaration.position.clone());

    let local = context.create_local(declaration.value.name.value.clone());
    context.push_positioned_instruction(
        FireInstruction::StoreLocal(local),
        declaration.position.clone(),
    );
    Ok(())
}

pub fn generate_local_type_declaration(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedTypeDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    let value = match &declaration.value.value {
        Some(value) => value,
        None => {
            return generate_structured_local_type_declaration(
                env,
                context,
                declaration,
                immutable,
            );
        }
    };

    match generate_type_expression(env, context, value) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    }

    let local = context.create_local(declaration.value.name.value.clone());
    context.push_positioned_instruction(
        FireInstruction::StoreLocal(local),
        declaration.position.clone(),
    );

    Ok(())
}

pub fn generate_structured_local_type_declaration(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedTypeDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    let literal = FireTypeLiteral {
        supers: declaration.value.supers.clone(),
        fields: declaration.value.fields.clone(),
        functions: declaration.value.functions.clone(),
    };

    match generate_type_literal(env, context, &literal, declaration.position.clone()) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    };
    generate_make_immutable_if_needed(context, immutable, declaration.position.clone());

    let local = context.create_local(declaration.value.name.value.clone());
    context.push_positioned_instruction(
        FireInstruction::StoreLocal(local),
        declaration.position.clone(),
    );
    Ok(())
}

pub fn generate_structured_global_type(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    type_ptr: FireHeapPtr,
    declaration: &FirePositionedTypeDeclaration,
) -> Result<(), FireError> {
    context.push_positioned_instruction(
        FireInstruction::PushHeapRef(type_ptr),
        declaration.position.clone(),
    );

    for super_type in &declaration.value.supers {
        match generate_expression(env, context, super_type) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating structured global type super".to_string(),
                )));
            }
        }
    }

    context.push_positioned_instruction(
        FireInstruction::CreateSuperType(declaration.value.supers.len()),
        declaration.position.clone(),
    );

    context.push_positioned_instruction(FireInstruction::StoreHeap, declaration.position.clone());

    for binded_field in &declaration.value.fields {
        let (field, immutable) = match binded_field {
            FireBinded::Mutable(field) => (field, false),
            FireBinded::Immutable(field) => (field, true),
        };
        context.push_positioned_instruction(
            FireInstruction::PushHeap(type_ptr),
            field.position.clone(),
        );

        let name = env.ensure_pooled_name_ptr(field.value.name.value.clone());

        match &field.value.value {
            Some(value) => match generate_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating structured global type field".to_string(),
                    )));
                }
            },

            None => {
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Cell(FireCell::Nil),
                    field.position.clone(),
                );
            }
        }

        generate_make_immutable_if_needed(context, immutable, field.position.clone());
        context.push_positioned_instruction(
            FireInstruction::SetAttribute(name),
            field.position.clone(),
        );
    }

    for binded_function in &declaration.value.functions {
        let (function, immutable) = match binded_function {
            FireBinded::Mutable(function) => (function, false),
            FireBinded::Immutable(function) => (function, true),
        };
        context.push_positioned_instruction(
            FireInstruction::PushHeap(type_ptr),
            function.position.clone(),
        );

        let name = env.ensure_pooled_name_ptr(function.value.name.value.clone());

        let value = match generate_function_declaration_value(env, context, function) {
            Ok(value) => value,
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating structured global type function".to_string(),
                )));
            }
        };

        context.push_const_and_const_instruction(
            env,
            FireValue::Box(value),
            function.position.clone(),
        );

        generate_make_immutable_if_needed(context, immutable, function.position.clone());
        context.push_positioned_instruction(
            FireInstruction::SetAttribute(name),
            function.position.clone(),
        );
    }

    Ok(())
}

pub fn generate_assignment(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    assignment: &FireAssignStatement,
) -> Result<(), FireError> {
    match assignment {
        FireAssignStatement::Assign { target, value } => {
            generate_assignment_value(env, context, target, value, None)
        }
        FireAssignStatement::AddAssign { target, value } => {
            generate_assignment_value(env, context, target, value, Some(FireInstruction::Add))
        }
        FireAssignStatement::SubtractAssign { target, value } => {
            generate_assignment_value(env, context, target, value, Some(FireInstruction::Subtract))
        }
        FireAssignStatement::MultiplyAssign { target, value } => {
            generate_assignment_value(env, context, target, value, Some(FireInstruction::Multiply))
        }
        FireAssignStatement::DivideAssign { target, value } => {
            generate_assignment_value(env, context, target, value, Some(FireInstruction::Divide))
        }
        FireAssignStatement::PowerAssign { target, value } => {
            generate_assignment_value(env, context, target, value, Some(FireInstruction::Power))
        }
        FireAssignStatement::RemainderAssign { target, value } => generate_assignment_value(
            env,
            context,
            target,
            value,
            Some(FireInstruction::Remainder),
        ),
    }
}

pub fn generate_assignment_value(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    target: &FirePositionedExpression,
    value: &FirePositionedExpression,
    operation: Option<FireInstruction>,
) -> Result<(), FireError> {
    let identifier = match &target.value {
        FireExpression::Identifier(identifier) => identifier,
        FireExpression::AttributeAccess(attribute) => {
            return generate_attribute_assignment(
                env,
                context,
                attribute,
                value,
                operation,
                target.position.clone(),
            );
        }
        FireExpression::Index(index) => {
            return generate_index_assignment(
                env,
                context,
                index,
                value,
                operation,
                target.position.clone(),
            );
        }
        FireExpression::MemberAccess(member) => {
            return generate_member_assignment(
                env,
                context,
                member,
                value,
                operation,
                target.position.clone(),
            );
        }
        _ => {
            return Err(FireError::new_positioned_message(
                "unsupported assignment target".to_string(),
                target.position.clone(),
            ));
        }
    };

    let local = context.get_local(&identifier.value);
    let global = if local.is_none() {
        get_allocated_global(env, context, &identifier.value)
    } else {
        None
    };

    match &global {
        Some(FireBinded::Mutable(value_ptr)) => {
            context.push_positioned_instruction(
                FireInstruction::PushHeapRef(*value_ptr),
                target.position.clone(),
            );
        }
        Some(FireBinded::Immutable(_)) => {
            return Err(FireError::CannotMutateImmutable);
        }
        None => {}
    }

    match operation {
        Some(operation) => {
            match local {
                Some(local) => {
                    context.push_positioned_instruction(
                        FireInstruction::PushLocal(local),
                        target.position.clone(),
                    );
                }
                None => match &global {
                    Some(FireBinded::Mutable(value_ptr)) => {
                        context.push_positioned_instruction(
                            FireInstruction::PushHeap(*value_ptr),
                            target.position.clone(),
                        );
                    }
                    Some(FireBinded::Immutable(_)) => {
                        return Err(FireError::CannotMutateImmutable);
                    }
                    None => {
                        return Err(FireError::new_positioned_message(
                            format!("unknown assignment target '{}'", identifier.value,),
                            identifier.position.clone(),
                        ));
                    }
                },
            }

            match generate_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generator_utils".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(operation, target.position.clone());
        }
        None => match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        },
    }

    match local {
        Some(local) => {
            context.push_positioned_instruction(
                FireInstruction::StoreLocal(local),
                target.position.clone(),
            );
            Ok(())
        }
        None => match &global {
            Some(_) => {
                context.push_positioned_instruction(
                    FireInstruction::StoreHeap,
                    target.position.clone(),
                );
                Ok(())
            }
            None => Err(FireError::new_positioned_message(
                format!("unknown assignment target '{}'", identifier.value,),
                identifier.position.clone(),
            )),
        },
    }
}

pub fn generate_index_assignment(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    index: &FireIndexExpression,
    value: &FirePositionedExpression,
    operation: Option<FireInstruction>,
    pos: FirePosition,
) -> Result<(), FireError> {
    if operation.is_none() {
        match generate_expression(env, context, &index.object) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        match generate_expression(env, context, &index.index) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        context.push_positioned_instruction(FireInstruction::SetIndex, pos);
        return Ok(());
    }

    let object_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &index.object) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::StoreLocal(object_local), pos.clone());

    let index_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &index.index) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::StoreLocal(index_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(index_local), pos.clone());

    match operation {
        Some(operation) => {
            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
            context
                .push_positioned_instruction(FireInstruction::PushLocal(index_local), pos.clone());
            context.push_positioned_instruction(FireInstruction::GetIndex, pos.clone());

            match generate_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generator_utils".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(operation, pos.clone());
        }
        None => unreachable!(),
    }

    context.push_positioned_instruction(FireInstruction::SetIndex, pos);
    Ok(())
}

pub fn generate_attribute_assignment(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    attribute: &FireAttributeAccessExpression,
    value: &FirePositionedExpression,
    operation: Option<FireInstruction>,
    pos: FirePosition,
) -> Result<(), FireError> {
    let name = env.ensure_pooled_name_ptr(attribute.name.value.clone());

    if operation.is_none() {
        match generate_expression(env, context, &attribute.object) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        context.push_positioned_instruction(FireInstruction::SetAttribute(name), pos);
        return Ok(());
    }

    let object_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &attribute.object) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::StoreLocal(object_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());

    match operation {
        Some(operation) => {
            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
            context.push_positioned_instruction(FireInstruction::GetAttribute(name), pos.clone());

            match generate_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generator_utils".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(operation, pos.clone());
        }
        None => unreachable!(),
    }

    context.push_positioned_instruction(FireInstruction::SetAttribute(name), pos);
    Ok(())
}

pub fn generate_binary_operator(
    context: &mut FireGeneratorContext,
    operator: &FireBinaryOperator,
    pos: FirePosition,
) {
    let instruction = match operator {
        FireBinaryOperator::Add => FireInstruction::Add,
        FireBinaryOperator::Subtract => FireInstruction::Subtract,
        FireBinaryOperator::Multiply => FireInstruction::Multiply,
        FireBinaryOperator::Divide => FireInstruction::Divide,
        FireBinaryOperator::Power => FireInstruction::Power,
        FireBinaryOperator::Remainder => FireInstruction::Remainder,
        FireBinaryOperator::Concat => FireInstruction::Concat,
        FireBinaryOperator::NonShortCircuitAnd => FireInstruction::And,
        FireBinaryOperator::NonShortCircuitOr => FireInstruction::Or,
        FireBinaryOperator::ShortCircuitAnd | FireBinaryOperator::ShortCircuitOr => {
            unreachable!("short-circuit operators are generated separately")
        }
        FireBinaryOperator::Equals => FireInstruction::Equals,
        FireBinaryOperator::NotEquals => FireInstruction::NotEquals,
        FireBinaryOperator::GreaterThan => FireInstruction::GreaterThan,
        FireBinaryOperator::GreaterEqualsThan => FireInstruction::GreaterEqualsThan,
        FireBinaryOperator::LessThan => FireInstruction::LessThan,
        FireBinaryOperator::LessEqualsThan => FireInstruction::LessEqualsThan,
        FireBinaryOperator::As => FireInstruction::Convert,
    };

    context.push_positioned_instruction(instruction, pos);
}

pub fn generate_member_assignment(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    member: &FireMemberAccessExpression,
    value: &FirePositionedExpression,
    operation: Option<FireInstruction>,
    pos: FirePosition,
) -> Result<(), FireError> {
    let name = env.ensure_pooled_name_ptr(member.name.value.clone());

    if operation.is_none() {
        match generate_expression(env, context, &member.object) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        context.push_positioned_instruction(FireInstruction::SetMember(name), pos);
        return Ok(());
    }

    let object_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &member.object) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::StoreLocal(object_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());

    match operation {
        Some(operation) => {
            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
            context.push_positioned_instruction(FireInstruction::GetMember(name), pos.clone());

            match generate_expression(env, context, value) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generator_utils".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(operation, pos.clone());
        }
        None => unreachable!(),
    }

    context.push_positioned_instruction(FireInstruction::SetMember(name), pos);
    Ok(())
}

pub fn generate_local_module_declaration(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedModuleDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    context.push_positioned_instruction(
        FireInstruction::CreateEmptyModule,
        declaration.position.clone(),
    );

    for binded_declaration in &declaration.value.body {
        let declaration_value = match binded_declaration {
            FireBinded::Mutable(declaration) | FireBinded::Immutable(declaration) => declaration,
        };

        let name = match declaration_value {
            FireDeclaration::Var(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::As(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Function(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Type(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Module(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Operation(declaration) => declaration.value.name.value.clone(),
        };

        let name_ptr = env.ensure_pooled_name_ptr(name);

        let member_pos = declaration_position(declaration_value);
        context.push_positioned_instruction(FireInstruction::Duplicate, member_pos.clone());

        match declaration_value {
            FireDeclaration::Var(declaration) => match &declaration.value.value {
                Some(value) => {
                    match generate_expression(env, context, value) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating generator_utils".to_string(),
                            )));
                        }
                    };
                }
                None => {
                    context.push_const_and_const_instruction(
                        env,
                        FireValue::Cell(FireCell::Nil),
                        member_pos.clone(),
                    );
                }
            },

            FireDeclaration::As(declaration) => {
                match generate_expression(env, context, &declaration.value.value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
            }

            FireDeclaration::Function(declaration) => {
                let value = match generate_function_declaration_value(env, context, declaration) {
                    Ok(v) => v,
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(value),
                    member_pos.clone(),
                );
            }

            FireDeclaration::Operation(declaration) => {
                let value = match generate_operation_declaration_value(env, context, declaration) {
                    Ok(v) => v,
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(value),
                    member_pos.clone(),
                );
            }

            FireDeclaration::Type(declaration) => match &declaration.value.value {
                Some(value) => {
                    match generate_type_expression(env, context, value) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating generator_utils".to_string(),
                            )));
                        }
                    };
                }
                None => {
                    let literal = FireTypeLiteral {
                        supers: declaration.value.supers.clone(),
                        fields: declaration.value.fields.clone(),
                        functions: declaration.value.functions.clone(),
                    };

                    match generate_type_literal(env, context, &literal, member_pos.clone()) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating generator_utils".to_string(),
                            )));
                        }
                    };
                }
            },

            FireDeclaration::Module(declaration) => {
                match generate_module_declaration_value(env, context, declaration) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
            }
        }

        context.push_positioned_instruction(FireInstruction::SetMember(name_ptr), member_pos);
    }
    generate_make_immutable_if_needed(context, immutable, declaration.position.clone());
    let local = context.create_local(declaration.value.name.value.clone());
    context.push_positioned_instruction(
        FireInstruction::StoreLocal(local),
        declaration.position.clone(),
    );

    Ok(())
}

pub fn generate_module_declaration_value(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    declaration: &FirePositionedModuleDeclaration,
) -> Result<(), FireError> {
    context.push_positioned_instruction(
        FireInstruction::CreateEmptyModule,
        declaration.position.clone(),
    );

    for binded_declaration in &declaration.value.body {
        let declaration_value = match binded_declaration {
            FireBinded::Mutable(declaration) | FireBinded::Immutable(declaration) => declaration,
        };

        let name = match declaration_value {
            FireDeclaration::Var(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::As(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Function(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Type(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Module(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Operation(declaration) => declaration.value.name.value.clone(),
        };

        let name_ptr = env.ensure_pooled_name_ptr(name);

        let member_pos = declaration_position(declaration_value);
        context.push_positioned_instruction(FireInstruction::Duplicate, member_pos.clone());

        match declaration_value {
            FireDeclaration::Var(declaration) => match &declaration.value.value {
                Some(value) => match generate_expression(env, context, value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                },
                None => context.push_const_and_const_instruction(
                    env,
                    FireValue::Cell(FireCell::Nil),
                    member_pos.clone(),
                ),
            },

            FireDeclaration::As(declaration) => {
                match generate_expression(env, context, &declaration.value.value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
            }

            FireDeclaration::Function(declaration) => {
                let value = match generate_function_declaration_value(env, context, declaration) {
                    Ok(v) => v,
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(value),
                    member_pos.clone(),
                );
            }

            FireDeclaration::Operation(declaration) => {
                let value = match generate_operation_declaration_value(env, context, declaration) {
                    Ok(v) => v,
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
                context.push_const_and_const_instruction(
                    env,
                    FireValue::Box(value),
                    member_pos.clone(),
                );
            }

            FireDeclaration::Type(declaration) => match &declaration.value.value {
                Some(value) => match generate_type_expression(env, context, value) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                },
                None => {
                    let literal = FireTypeLiteral {
                        supers: declaration.value.supers.clone(),
                        fields: declaration.value.fields.clone(),
                        functions: declaration.value.functions.clone(),
                    };

                    match generate_type_literal(env, context, &literal, member_pos.clone()) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed while generating generator_utils".to_string(),
                            )));
                        }
                    };
                }
            },

            FireDeclaration::Module(declaration) => {
                match generate_module_declaration_value(env, context, declaration) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidState(
                            "failed while generating generator_utils".to_string(),
                        )));
                    }
                };
            }
        }

        context.push_positioned_instruction(FireInstruction::SetMember(name_ptr), member_pos);
    }

    Ok(())
}

pub fn generate_reserved_temporary_local(
    _env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    pos: FirePosition,
) -> usize {
    let local = context.create_temporary_local();

    if !context.is_local_allocated(local) {
        context.push_positioned_instruction(FireInstruction::ReserveLocal(local), pos);
        context.mark_local_allocated(local);
    }

    local
}

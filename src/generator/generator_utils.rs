use std::collections::{HashMap, HashSet};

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
    /// Per scope, the names in `scopes` that were bound by a type declaration.
    type_scopes: Vec<HashSet<String>>,
    /// Per scope, the names in `scopes` bound by a `const` declaration (or a
    /// `for each` variable). Only these refuse assignment: whether a binding
    /// can be reassigned is decided by its declaration alone, never by the
    /// value it holds.
    const_scopes: Vec<HashSet<String>>,
    /// Globals bound by a type declaration.
    type_globals: HashSet<String>,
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
            type_scopes: vec![HashSet::new()],
            const_scopes: vec![HashSet::new()],
            type_globals: HashSet::new(),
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
            type_scopes: vec![HashSet::new()],
            const_scopes: vec![HashSet::new()],
            type_globals: self.type_globals.clone(),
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
        self.unmark_type_name(&name);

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
        self.unmark_type_name(&name);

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

    /// A new local named `name` in the current scope starts as a plain `var`
    /// binding: it is neither a type nor a const until marked.
    fn unmark_type_name(&mut self, name: &str) {
        match self.type_scopes.last_mut() {
            Some(types) => {
                types.remove(name);
            }
            None => {}
        }

        match self.const_scopes.last_mut() {
            Some(consts) => {
                consts.remove(name);
            }
            None => {}
        }
    }

    /// Records that the local `name`, just created in the current scope, is a
    /// const binding: assigning to it is an error.
    pub fn mark_local_const(&mut self, name: String) {
        while self.const_scopes.len() < self.scopes.len() {
            self.const_scopes.push(HashSet::new());
        }

        match self.const_scopes.last_mut() {
            Some(consts) => {
                consts.insert(name);
            }
            None => {}
        }
    }

    /// Whether the innermost local named `name` is a const binding.
    pub fn is_const_local(&self, name: &str) -> bool {
        let mut index = self.scopes.len();

        while index > 0 {
            index -= 1;

            let scope = match self.scopes.get(index) {
                Some(scope) => scope,
                None => continue,
            };

            if scope.contains_key(name) {
                return match self.const_scopes.get(index) {
                    Some(consts) => consts.contains(name),
                    None => false,
                };
            }
        }

        false
    }

    /// Records that the local `name`, just created in the current scope, holds
    /// a declared type.
    pub fn mark_local_type(&mut self, name: String) {
        while self.type_scopes.len() < self.scopes.len() {
            self.type_scopes.push(HashSet::new());
        }

        match self.type_scopes.last_mut() {
            Some(types) => {
                types.insert(name);
            }
            None => {}
        }
    }

    pub fn mark_global_type(&mut self, name: String) {
        self.type_globals.insert(name);
    }

    /// Whether `name` currently refers to a declared type: the innermost local
    /// with that name, or else a global.
    pub fn is_type_name(&self, name: &str) -> bool {
        let mut index = self.scopes.len();

        while index > 0 {
            index -= 1;

            let scope = match self.scopes.get(index) {
                Some(scope) => scope,
                None => continue,
            };

            if scope.contains_key(name) {
                return match self.type_scopes.get(index) {
                    Some(types) => types.contains(name),
                    None => false,
                };
            }
        }

        self.type_globals.contains(name)
    }

    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
        self.type_scopes.push(HashSet::new());
        self.const_scopes.push(HashSet::new());
        self.scope_starts.push(self.next_local);
    }

    pub fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
            self.type_scopes.pop();
            self.const_scopes.pop();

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
        FireDeclaration::Function(declaration) => declaration.position.clone(),
        FireDeclaration::Type(declaration) => declaration.position.clone(),
        FireDeclaration::Module(declaration) => declaration.position.clone(),
        FireDeclaration::Operation(declaration) => declaration.position.clone(),
    }
}

/// `var a, b = x, y;` / `const a, b = x;` as locals. Every value is pushed,
/// left to right, before any name is bound, so the values see the bindings in
/// place before the declaration (`var a, b = b, a;` swaps outer names into new
/// ones). Names without a value are bound to nil.
pub fn generate_local_variable(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    variables: &FirePositionedVariablesDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    if variables.value.from_as {
        for name in &variables.value.names {
            if context.is_type_name(&name.name.value) {
                return Err(shadowed_type_error(&name.name));
            }
        }
    }

    for index in 0..variables.value.names.len() {
        let source = match variables.value.value_at(index) {
            Some(value) => FireValueSource::Expression(value),
            None => FireValueSource::Nil,
        };

        match generate_value_source(env, context, source, variables.position.clone()) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }

        generate_make_immutable_if_needed(context, immutable, variables.position.clone());
    }

    let mut locals = Vec::new();

    for name in &variables.value.names {
        locals.push(context.create_local(name.name.value.clone()));

        if immutable {
            context.mark_local_const(name.name.value.clone());
        }
    }

    for local in locals.into_iter().rev() {
        context.push_positioned_instruction(
            FireInstruction::BindLocal(local),
            variables.position.clone(),
        );
    }

    Ok(())
}

/// Where a declared or assigned value comes from.
#[derive(Debug, Clone, Copy)]
pub enum FireValueSource<'a> {
    Expression(&'a FirePositionedExpression),
    /// A temporary local that already holds the evaluated value.
    Local(usize),
    Nil,
}

pub fn generate_value_source(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    source: FireValueSource,
    pos: FirePosition,
) -> Result<(), FireError> {
    match source {
        FireValueSource::Expression(value) => match generate_expression(env, context, value) {
            Ok(()) => Ok(()),
            Err(e) => Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            ))),
        },
        FireValueSource::Local(local) => {
            context.push_positioned_instruction(FireInstruction::PushLocal(local), pos);
            Ok(())
        }
        FireValueSource::Nil => {
            context.push_const_and_const_instruction(env, FireValue::Cell(FireCell::Nil), pos);
            Ok(())
        }
    }
}

/// Returns one source per name/target (`count`). With a single name and at
/// most one value the value is generated in place, as before lists existed.
/// Otherwise every value is evaluated, left to right, into a temporary first,
/// so nothing is bound or assigned until all values are known; missing values
/// are nil.
pub fn generate_value_sources<'a>(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    values: &'a Vec<FirePositionedExpression>,
    count: usize,
) -> Result<Vec<FireValueSource<'a>>, FireError> {
    if count == 1 && values.len() <= 1 {
        return Ok(vec![match values.first() {
            Some(value) => FireValueSource::Expression(value),
            None => FireValueSource::Nil,
        }]);
    }

    let mut sources = Vec::new();

    for value in values {
        let local = generate_reserved_temporary_local(env, context, value.position.clone());

        match generate_expression(env, context, value) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidState(
                    "failed while generating generator_utils".to_string(),
                )));
            }
        }

        context
            .push_positioned_instruction(FireInstruction::BindLocal(local), value.position.clone());
        sources.push(FireValueSource::Local(local));
    }

    while sources.len() < count {
        sources.push(FireValueSource::Nil);
    }

    Ok(sources)
}

/// `var a, b = x, y;` / `const a, b = x, y;` inside a module body. Expects
/// the module on top of the stack and leaves it there; sets one member per
/// name. Const members are made immutable (deeply, like any const).
pub fn generate_module_member_variables(
    env: &mut FireEnv,
    context: &mut FireGeneratorContext,
    variables: &FirePositionedVariablesDeclaration,
    immutable: bool,
) -> Result<(), FireError> {
    let pos = variables.position.clone();

    let sources = match generate_value_sources(
        env,
        context,
        &variables.value.values,
        variables.value.names.len(),
    ) {
        Ok(sources) => sources,
        Err(e) => return Err(e),
    };

    for (name, source) in variables.value.names.iter().zip(sources) {
        let name_ptr = env.ensure_pooled_name_ptr(name.name.value.clone());

        context.push_positioned_instruction(FireInstruction::Duplicate, pos.clone());

        match generate_value_source(env, context, source, pos.clone()) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }

        generate_make_immutable_if_needed(context, immutable, pos.clone());
        context.push_positioned_instruction(FireInstruction::SetMember(name_ptr), pos.clone());
    }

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
    if immutable {
        context.mark_local_const(declaration.value.name.value.clone());
    }
    context.mark_local_type(declaration.value.name.value.clone());
    context.push_positioned_instruction(
        FireInstruction::BindLocal(local),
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
    if immutable {
        context.mark_local_const(declaration.value.name.value.clone());
    }
    context.mark_local_type(declaration.value.name.value.clone());
    context.push_positioned_instruction(
        FireInstruction::BindLocal(local),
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

/// `a, b op= x, y;`: with more than one target, every value is evaluated into
/// a temporary before the first target is assigned; targets are then assigned
/// left to right (each target's object/index is evaluated at its turn).
pub fn generate_assignment(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    assignment: &FireAssignStatement,
) -> Result<(), FireError> {
    let operation = match assignment.operator {
        FireAssignOperator::Assign => None,
        FireAssignOperator::Add => Some(FireInstruction::Add),
        FireAssignOperator::Subtract => Some(FireInstruction::Subtract),
        FireAssignOperator::Multiply => Some(FireInstruction::Multiply),
        FireAssignOperator::Divide => Some(FireInstruction::Divide),
        FireAssignOperator::Power => Some(FireInstruction::Power),
        FireAssignOperator::Remainder => Some(FireInstruction::Remainder),
    };

    let sources =
        match generate_value_sources(env, context, &assignment.values, assignment.targets.len()) {
            Ok(sources) => sources,
            Err(e) => return Err(e),
        };

    for (target, source) in assignment.targets.iter().zip(sources) {
        match generate_assignment_value(env, context, target, source, operation.clone()) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
    }

    Ok(())
}

pub fn generate_assignment_value(
    env: &mut FireEnv,

    context: &mut FireGeneratorContext,
    target: &FirePositionedExpression,
    value: FireValueSource,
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

    if local.is_some() && context.is_const_local(&identifier.value) {
        return Err(const_assignment_error(identifier));
    }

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
            return Err(const_assignment_error(identifier));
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

            match generate_value_source(env, context, value, target.position.clone()) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed while generating generator_utils".to_string(),
                    )));
                }
            }

            context.push_positioned_instruction(operation, target.position.clone());
        }
        None => match generate_value_source(env, context, value, target.position.clone()) {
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
    value: FireValueSource,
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

        match generate_value_source(env, context, value, pos.clone()) {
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

    context.push_positioned_instruction(FireInstruction::BindLocal(object_local), pos.clone());

    let index_local = generate_reserved_temporary_local(env, context, pos.clone());

    match generate_expression(env, context, &index.index) {
        Ok(()) => {}
        Err(e) => {
            return Err(e.push(FireError::InvalidState(
                "failed while generating generator_utils".to_string(),
            )));
        }
    }

    context.push_positioned_instruction(FireInstruction::BindLocal(index_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(index_local), pos.clone());

    match operation {
        Some(operation) => {
            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
            context
                .push_positioned_instruction(FireInstruction::PushLocal(index_local), pos.clone());
            context.push_positioned_instruction(FireInstruction::GetIndex, pos.clone());

            match generate_value_source(env, context, value, pos.clone()) {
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
    value: FireValueSource,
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

        match generate_value_source(env, context, value, pos.clone()) {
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

    context.push_positioned_instruction(FireInstruction::BindLocal(object_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());

    match operation {
        Some(operation) => {
            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
            context.push_positioned_instruction(FireInstruction::GetAttribute(name), pos.clone());

            match generate_value_source(env, context, value, pos.clone()) {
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
    value: FireValueSource,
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

        match generate_value_source(env, context, value, pos.clone()) {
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

    context.push_positioned_instruction(FireInstruction::BindLocal(object_local), pos.clone());
    context.push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());

    match operation {
        Some(operation) => {
            context
                .push_positioned_instruction(FireInstruction::PushLocal(object_local), pos.clone());
            context.push_positioned_instruction(FireInstruction::GetMember(name), pos.clone());

            match generate_value_source(env, context, value, pos.clone()) {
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
        let immutable = matches!(binded_declaration, FireBinded::Immutable(_));

        if let FireDeclaration::Var(variables) = declaration_value {
            match generate_module_member_variables(env, context, variables, immutable) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }

            continue;
        }

        let name = match declaration_value {
            FireDeclaration::Var(_) => unreachable!("module variables are generated above"),
            FireDeclaration::Function(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Type(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Module(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Operation(declaration) => declaration.value.name.value.clone(),
        };

        let name_ptr = env.ensure_pooled_name_ptr(name);

        let member_pos = declaration_position(declaration_value);
        context.push_positioned_instruction(FireInstruction::Duplicate, member_pos.clone());

        match declaration_value {
            FireDeclaration::Var(_) => unreachable!("module variables are generated above"),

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

        generate_make_immutable_if_needed(context, immutable, member_pos.clone());
        context.push_positioned_instruction(FireInstruction::SetMember(name_ptr), member_pos);
    }
    generate_make_immutable_if_needed(context, immutable, declaration.position.clone());
    let local = context.create_local(declaration.value.name.value.clone());
    if immutable {
        context.mark_local_const(declaration.value.name.value.clone());
    }
    context.push_positioned_instruction(
        FireInstruction::BindLocal(local),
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
        let immutable = matches!(binded_declaration, FireBinded::Immutable(_));

        if let FireDeclaration::Var(variables) = declaration_value {
            match generate_module_member_variables(env, context, variables, immutable) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }

            continue;
        }

        let name = match declaration_value {
            FireDeclaration::Var(_) => unreachable!("module variables are generated above"),
            FireDeclaration::Function(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Type(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Module(declaration) => declaration.value.name.value.clone(),
            FireDeclaration::Operation(declaration) => declaration.value.name.value.clone(),
        };

        let name_ptr = env.ensure_pooled_name_ptr(name);

        let member_pos = declaration_position(declaration_value);
        context.push_positioned_instruction(FireInstruction::Duplicate, member_pos.clone());

        match declaration_value {
            FireDeclaration::Var(_) => unreachable!("module variables are generated above"),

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

        generate_make_immutable_if_needed(context, immutable, member_pos.clone());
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

/// `p as Point;` where `Point` is a type: the statement would declare a
/// variable named `Point` and hide the type.
pub fn shadowed_type_error(name: &FirePositioned<String>) -> FireError {
    FireError::new_positioned_message(
        format!(
            "'as' declaration would hide the type '{0}': 'x as {0};' declares a variable named '{0}'. To convert, write 'var y = x as {0};'; to shadow the type on purpose, write 'var {0} = x;'",
            name.value
        ),
        name.position.clone(),
    )
}

/// Assigning to a name declared `const` (or a `for each` variable).
fn const_assignment_error(name: &FirePositioned<String>) -> FireError {
    FireError::Stack(vec![
        FireError::CannotMutateImmutable,
        FireError::new_positioned_message(
            format!(
                "cannot assign to '{}': it is declared const (declare it with 'var' to reassign it)",
                name.value
            ),
            name.position.clone(),
        ),
    ])
}

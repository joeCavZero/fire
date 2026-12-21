use crate::core::*;
use crate::generator::generate_ast_using;
use crate::parser::FireAST;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FireBinaryHeapId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireBinaryEntryKind {
    Program,
    Script,
}

#[derive(Debug, Clone)]
pub enum FireBinaryRef {
    Heap(FireBinaryHeapId),
    External(String),
}

#[derive(Debug, Clone)]
pub enum FireBinaryCell {
    Nil,
    Int(i64),
    Uint(u64),
    Float32(f32),
    Float64(f64),
    Byte(u8),
    Bool(bool),
    Reference(FireBinaryRef),
}

#[derive(Debug, Clone)]
pub enum FireBinaryBindedCell {
    Mutable(FireBinaryCell),
    Immutable(FireBinaryCell),
}

#[derive(Debug, Clone)]
pub enum FireBinaryType {
    Nil,
    Int,
    Uint,
    Float32,
    Float64,
    Byte,
    Bool,
    String,
    Object,
    Vector(Box<FireBinaryType>),
    Type,
    Module,
    Function,
    Operator,
    Thread,
    Custom(Vec<(String, FireBinaryBindedCell)>),
    Any,
}

#[derive(Debug, Clone)]
pub enum FireBinaryOpcode {
    PushConst(usize),
    MakeImmutable,
    PushLocal(usize),
    ReserveLocal(usize),
    StoreLocal(usize),
    PushHeap(FireBinaryRef),
    PushHeapRef(FireBinaryRef),
    StoreHeap,
    PushString(String),
    CreateEmptyObject,
    CreateEmptyModule,
    CreateVector(usize),
    CreateSuperType(usize),
    CreateVectorType,
    CreateTypedObject,
    Convert,
    Duplicate,
    Pop,
    Swap,
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Remainder,
    Negate,
    Concat,
    And,
    Or,
    Not,
    Equals,
    NotEquals,
    GreaterThan,
    GreaterEqualsThan,
    LessThan,
    LessEqualsThan,
    OperationCall,
    TryOperationCall,
    FunctionCall(usize),
    FunctionCallSpread(usize),
    TryFunctionCall(usize),
    TryFunctionCallSpread(usize),
    GetIndex,
    SetIndex,
    GetAttribute(String),
    SetAttribute(String),
    GetMember(String),
    SetMember(String),
    Jump(usize),
    JumpIfTrue(usize),
    JumpIfFalse(usize),
    Return,
}

#[derive(Debug, Clone)]
pub struct FireBinaryBytecode {
    pub bytecode: Vec<FireBinaryOpcode>,
    pub positions: Vec<FirePosition>,
    pub consts: Vec<FireBinaryValue>,
    pub using_values: Vec<FireBinaryRef>,
}

#[derive(Debug, Clone)]
pub enum FireBinaryValue {
    Cell(FireBinaryCell),
    String(String),
    Object(Vec<(String, FireBinaryBindedCell)>),
    Vector(Vec<FireBinaryBindedCell>),
    Type(FireBinaryType),
    Module(Vec<(String, FireBinaryBindedCell)>),
    Function {
        code: FireBinaryBytecode,
        params: FireBytecodeFunctionParams,
    },
    Operation(FireBinaryBytecode),
}

#[derive(Debug, Clone)]
pub struct FireBinaryHeapValue {
    pub id: FireBinaryHeapId,
    pub value: FireBinaryValue,
}

#[derive(Debug, Clone)]
pub struct FireBinaryGlobal {
    pub name: String,
    pub mutable: bool,
    pub value: FireBinaryRef,
}

#[derive(Debug, Clone)]
pub struct FireBinaryFile {
    pub header: super::FireBinaryHeader,
    pub entry_kind: FireBinaryEntryKind,
    pub heap: Vec<FireBinaryHeapValue>,
    pub globals: Vec<FireBinaryGlobal>,
    pub init: Option<FireBinaryRef>,
}

fn invalid(message: String) -> FireError {
    FireError::InvalidState(format!("Fireuin binary: {message}"))
}

struct Collector<'a> {
    env: &'a FireEnv,
    options: &'a super::FireBinaryBuildOptions,
    ids: HashMap<FireHeapPtr, FireBinaryHeapId>,
    external: HashMap<FireHeapPtr, String>,
    values: Vec<Option<FireBinaryValue>>,
}

impl<'a> Collector<'a> {
    fn name(&self, ptr: FireNamePoolPtr) -> Result<String, FireError> {
        match self.env.get_pooled_name(ptr) {
            Some(v) => Ok(v.clone()),
            None => Err(invalid(format!("name pool pointer {} is missing", ptr.0))),
        }
    }
    fn reference(&mut self, ptr: FireHeapPtr) -> Result<FireBinaryRef, FireError> {
        if let Some(name) = self.external.get(&ptr) {
            return Ok(FireBinaryRef::External(name.clone()));
        }
        if let Some(id) = self.ids.get(&ptr) {
            return Ok(FireBinaryRef::Heap(*id));
        }
        let id = FireBinaryHeapId(self.values.len() as u32);
        self.ids.insert(ptr, id);
        self.values.push(None);
        let value = match self.env.get_heap(ptr) {
            Some(v) => v.clone(),
            None => return Err(invalid(format!("heap pointer {} is missing", ptr.0))),
        };
        let encoded = match self.value(&value) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        self.values[id.0 as usize] = Some(encoded);
        Ok(FireBinaryRef::Heap(id))
    }
    fn cell(&mut self, cell: &FireCell) -> Result<FireBinaryCell, FireError> {
        match cell {
            FireCell::Nil => Ok(FireBinaryCell::Nil),
            FireCell::Int(v) => Ok(FireBinaryCell::Int(*v as i64)),
            FireCell::Uint(v) => Ok(FireBinaryCell::Uint(*v as u64)),
            FireCell::Float32(v) => Ok(FireBinaryCell::Float32(*v)),
            FireCell::Float64(v) => Ok(FireBinaryCell::Float64(*v)),
            FireCell::Byte(v) => Ok(FireBinaryCell::Byte(*v)),
            FireCell::Bool(v) => Ok(FireBinaryCell::Bool(*v)),
            FireCell::Reference(v) => match self.reference(*v) {
                Ok(r) => Ok(FireBinaryCell::Reference(r)),
                Err(e) => Err(e),
            },
        }
    }
    fn binded(&mut self, value: &FireBindedCell) -> Result<FireBinaryBindedCell, FireError> {
        match value {
            FireBinded::Mutable(v) => match self.cell(v) {
                Ok(v) => Ok(FireBinaryBindedCell::Mutable(v)),
                Err(e) => Err(e),
            },
            FireBinded::Immutable(v) => match self.cell(v) {
                Ok(v) => Ok(FireBinaryBindedCell::Immutable(v)),
                Err(e) => Err(e),
            },
        }
    }
    fn fields(
        &mut self,
        fields: &HashMap<FireNamePoolPtr, FireBindedCell>,
    ) -> Result<Vec<(String, FireBinaryBindedCell)>, FireError> {
        let mut source: Vec<_> = fields.iter().collect();
        source.sort_by_key(|(name, _)| self.env.get_pooled_name(**name).cloned());
        let mut out = Vec::with_capacity(source.len());
        for (name, value) in source {
            let name = match self.name(*name) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            let value = match self.binded(value) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            out.push((name, value));
        }
        Ok(out)
    }
    fn typing(&mut self, value: &FireType) -> Result<FireBinaryType, FireError> {
        match value {
            FireType::Nil => Ok(FireBinaryType::Nil),
            FireType::Int => Ok(FireBinaryType::Int),
            FireType::Uint => Ok(FireBinaryType::Uint),
            FireType::Float32 => Ok(FireBinaryType::Float32),
            FireType::Float64 => Ok(FireBinaryType::Float64),
            FireType::Byte => Ok(FireBinaryType::Byte),
            FireType::Bool => Ok(FireBinaryType::Bool),
            FireType::String => Ok(FireBinaryType::String),
            FireType::Object => Ok(FireBinaryType::Object),
            FireType::Vector(v) => match self.typing(v) {
                Ok(v) => Ok(FireBinaryType::Vector(Box::new(v))),
                Err(e) => Err(e),
            },
            FireType::Type => Ok(FireBinaryType::Type),
            FireType::Module => Ok(FireBinaryType::Module),
            FireType::Function => Ok(FireBinaryType::Function),
            FireType::Operator => Ok(FireBinaryType::Operator),
            FireType::Thread => Ok(FireBinaryType::Thread),
            FireType::Any => Ok(FireBinaryType::Any),
            FireType::Custom(v) => match self.fields(&v.fields) {
                Ok(v) => Ok(FireBinaryType::Custom(v)),
                Err(e) => Err(e),
            },
        }
    }
    fn instruction(&mut self, i: &FireInstruction) -> Result<FireBinaryOpcode, FireError> {
        use FireBinaryOpcode as O;
        Ok(match i {
            FireInstruction::PushConst(v) => O::PushConst(*v),
            FireInstruction::MakeImmutable => O::MakeImmutable,
            FireInstruction::PushLocal(v) => O::PushLocal(*v),
            FireInstruction::ReserveLocal(v) => O::ReserveLocal(*v),
            FireInstruction::StoreLocal(v) => O::StoreLocal(*v),
            FireInstruction::PushHeap(v) => O::PushHeap(match self.reference(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            FireInstruction::PushHeapRef(v) => O::PushHeapRef(match self.reference(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            FireInstruction::StoreHeap => O::StoreHeap,
            FireInstruction::PushString(v) => O::PushString(match self.name(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            FireInstruction::CreateEmptyObject => O::CreateEmptyObject,
            FireInstruction::CreateEmptyModule => O::CreateEmptyModule,
            FireInstruction::CreateVector(v) => O::CreateVector(*v),
            FireInstruction::CreateSuperType(v) => O::CreateSuperType(*v),
            FireInstruction::CreateVectorType => O::CreateVectorType,
            FireInstruction::CreateTypedObject => O::CreateTypedObject,
            FireInstruction::Convert => O::Convert,
            FireInstruction::Duplicate => O::Duplicate,
            FireInstruction::Pop => O::Pop,
            FireInstruction::Swap => O::Swap,
            FireInstruction::Add => O::Add,
            FireInstruction::Subtract => O::Subtract,
            FireInstruction::Multiply => O::Multiply,
            FireInstruction::Divide => O::Divide,
            FireInstruction::Power => O::Power,
            FireInstruction::Remainder => O::Remainder,
            FireInstruction::Negate => O::Negate,
            FireInstruction::Concat => O::Concat,
            FireInstruction::And => O::And,
            FireInstruction::Or => O::Or,
            FireInstruction::Not => O::Not,
            FireInstruction::Equals => O::Equals,
            FireInstruction::NotEquals => O::NotEquals,
            FireInstruction::GreaterThan => O::GreaterThan,
            FireInstruction::GreaterEqualsThan => O::GreaterEqualsThan,
            FireInstruction::LessThan => O::LessThan,
            FireInstruction::LessEqualsThan => O::LessEqualsThan,
            FireInstruction::OperationCall => O::OperationCall,
            FireInstruction::TryOperationCall => O::TryOperationCall,
            FireInstruction::FunctionCall(v) => O::FunctionCall(*v),
            FireInstruction::FunctionCallSpread(v) => O::FunctionCallSpread(*v),
            FireInstruction::TryFunctionCall(v) => O::TryFunctionCall(*v),
            FireInstruction::TryFunctionCallSpread(v) => O::TryFunctionCallSpread(*v),
            FireInstruction::GetIndex => O::GetIndex,
            FireInstruction::SetIndex => O::SetIndex,
            FireInstruction::GetAttribute(v) => O::GetAttribute(match self.name(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            FireInstruction::SetAttribute(v) => O::SetAttribute(match self.name(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            FireInstruction::GetMember(v) => O::GetMember(match self.name(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            FireInstruction::SetMember(v) => O::SetMember(match self.name(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            FireInstruction::Jump(v) => O::Jump(*v),
            FireInstruction::JumpIfTrue(v) => O::JumpIfTrue(*v),
            FireInstruction::JumpIfFalse(v) => O::JumpIfFalse(*v),
            FireInstruction::Return => O::Return,
        })
    }
    fn code(
        &mut self,
        code: &[FireInstruction],
        positions: &[FirePosition],
        consts: &[FireValue],
        using: &[FireHeapPtr],
    ) -> Result<FireBinaryBytecode, FireError> {
        let mut bytecode = Vec::with_capacity(code.len());
        for i in code {
            bytecode.push(match self.instruction(i) {
                Ok(v) => v,
                Err(e) => return Err(e),
            });
        }
        let mut constants = Vec::with_capacity(consts.len());
        for v in consts {
            constants.push(match self.value(v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            });
        }
        let mut using_values = Vec::with_capacity(using.len());
        for v in using {
            using_values.push(match self.reference(*v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            });
        }
        Ok(FireBinaryBytecode {
            bytecode,
            positions: if self.options.strip_positions {
                Vec::new()
            } else {
                positions.to_vec()
            },
            consts: constants,
            using_values,
        })
    }
    fn value(&mut self, value: &FireValue) -> Result<FireBinaryValue, FireError> {
        match value {
            FireValue::Cell(v) => match self.cell(v) {
                Ok(v) => Ok(FireBinaryValue::Cell(v)),
                Err(e) => Err(e),
            },
            FireValue::Box(FireBox::String(v)) => Ok(FireBinaryValue::String(v.clone())),
            FireValue::Box(FireBox::Object(v)) => match self.fields(&v.fields) {
                Ok(v) => Ok(FireBinaryValue::Object(v)),
                Err(e) => Err(e),
            },
            FireValue::Box(FireBox::Vector(v)) => {
                let mut out = Vec::new();
                for x in &v.values {
                    out.push(match self.binded(x) {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    });
                }
                Ok(FireBinaryValue::Vector(out))
            }
            FireValue::Box(FireBox::Type(v)) => match self.typing(v) {
                Ok(v) => Ok(FireBinaryValue::Type(v)),
                Err(e) => Err(e),
            },
            FireValue::Box(FireBox::Module(v)) => match self.fields(&v.members) {
                Ok(v) => Ok(FireBinaryValue::Module(v)),
                Err(e) => Err(e),
            },
            FireValue::Box(FireBox::Function(FireFunction::Bytecode(v))) => {
                match self.code(&v.bytecode, &v.positions, &v.consts, &v.using_values) {
                    Ok(code) => Ok(FireBinaryValue::Function {
                        code,
                        params: v.params.clone(),
                    }),
                    Err(e) => Err(e),
                }
            }
            FireValue::Box(FireBox::Function(FireFunction::Native(_))) => Err(invalid(
                "native function is not an external named value".to_string(),
            )),
            FireValue::Box(FireBox::Operation(FireOperation::Bytecode(v))) => {
                match self.code(&v.bytecode, &v.positions, &v.consts, &v.using_values) {
                    Ok(v) => Ok(FireBinaryValue::Operation(v)),
                    Err(e) => Err(e),
                }
            }
            FireValue::Box(FireBox::Operation(FireOperation::Native(_))) => Err(invalid(
                "native operation is not an external named value".to_string(),
            )),
            FireValue::Box(FireBox::Thread(_)) => {
                Err(invalid("runtime threads cannot be serialized".to_string()))
            }
        }
    }
}

pub fn fire_binary_from_unit(
    env: &FireEnv,
    unit: &FireUnit,
    options: &super::FireBinaryBuildOptions,
) -> Result<FireBinaryFile, FireError> {
    fire_binary_from_unit_kind(env, unit, FireBinaryEntryKind::Program, options)
}

pub fn fire_binary_compile_ast_using_env(
    env: &mut FireEnv,
    ast: &FireAST,
    using_unit: &FireUnit,
    options: &super::FireBinaryBuildOptions,
) -> Result<FireBinaryFile, FireError> {
    let kind = match ast {
        FireAST::Script(_) => FireBinaryEntryKind::Script,
        FireAST::Program(_) => FireBinaryEntryKind::Program,
    };
    let unit = match generate_ast_using(env, ast, using_unit) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    fire_binary_from_unit_using(env, &unit, using_unit, kind, options)
}

pub fn fire_binary_from_unit_kind(
    env: &FireEnv,
    unit: &FireUnit,
    entry_kind: FireBinaryEntryKind,
    options: &super::FireBinaryBuildOptions,
) -> Result<FireBinaryFile, FireError> {
    let using = FireUnit::library();
    fire_binary_from_unit_using(env, unit, &using, entry_kind, options)
}

pub fn fire_binary_from_unit_using(
    env: &FireEnv,
    unit: &FireUnit,
    using_unit: &FireUnit,
    entry_kind: FireBinaryEntryKind,
    options: &super::FireBinaryBuildOptions,
) -> Result<FireBinaryFile, FireError> {
    let mut external = HashMap::new();
    for (name, value) in using_unit.globals() {
        if let Some(text) = env.get_pooled_name(*name) {
            external.insert(*value.value(), text.clone());
        }
    }
    for (name, value) in unit.globals() {
        let is_native = matches!(
            env.get_heap(*value.value()),
            Some(FireValue::Box(FireBox::Function(FireFunction::Native(_))))
                | Some(FireValue::Box(FireBox::Operation(FireOperation::Native(_))))
        );
        if is_native {
            if let Some(text) = env.get_pooled_name(*name) {
                external.insert(*value.value(), text.clone());
            }
        }
    }
    let mut c = Collector {
        env,
        options,
        ids: HashMap::new(),
        external,
        values: Vec::new(),
    };
    let mut source: Vec<_> = unit.globals().iter().collect();
    source.sort_by_key(|(n, _)| env.get_pooled_name(**n).cloned());
    let mut globals = Vec::new();
    for (name, value) in source {
        let name = match c.name(*name) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let reference = match c.reference(*value.value()) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        globals.push(FireBinaryGlobal {
            name,
            mutable: matches!(value, FireBinded::Mutable(_)),
            value: reference,
        });
    }
    let init = match unit.init() {
        Some(v) => Some(match c.reference(v) {
            Ok(v) => v,
            Err(e) => return Err(e),
        }),
        None => None,
    };
    let mut heap = Vec::new();
    for (index, value) in c.values.into_iter().enumerate() {
        match value {
            Some(v) => heap.push(FireBinaryHeapValue {
                id: FireBinaryHeapId(index as u32),
                value: v,
            }),
            None => return Err(invalid("incomplete heap graph".to_string())),
        }
    }
    Ok(FireBinaryFile {
        header: super::FireBinaryHeader::new(),
        entry_kind,
        heap,
        globals,
        init,
    })
}

struct Loader<'a> {
    env: &'a mut FireEnv,
    ptrs: Vec<FireHeapPtr>,
    using: &'a FireUnit,
}
impl<'a> Loader<'a> {
    fn reference(&mut self, r: &FireBinaryRef) -> Result<FireHeapPtr, FireError> {
        match r {
            FireBinaryRef::Heap(id) => match self.ptrs.get(id.0 as usize) {
                Some(v) => Ok(*v),
                None => Err(invalid("heap id out of range".to_string())),
            },
            FireBinaryRef::External(name) => {
                let n = self.env.ensure_pooled_name_ptr(name.clone());
                match self.using.get_global_ptr(n) {
                    Some(v) => Ok(v),
                    None => Err(invalid(format!("unresolved external global: {name}"))),
                }
            }
        }
    }
    fn cell(&mut self, v: &FireBinaryCell) -> Result<FireCell, FireError> {
        match v {
            FireBinaryCell::Nil => Ok(FireCell::Nil),
            FireBinaryCell::Int(v) => match isize::try_from(*v) {
                Ok(v) => Ok(FireCell::Int(v)),
                Err(_) => Err(invalid("int does not fit this architecture".to_string())),
            },
            FireBinaryCell::Uint(v) => match usize::try_from(*v) {
                Ok(v) => Ok(FireCell::Uint(v)),
                Err(_) => Err(invalid("uint does not fit this architecture".to_string())),
            },
            FireBinaryCell::Float32(v) => Ok(FireCell::Float32(*v)),
            FireBinaryCell::Float64(v) => Ok(FireCell::Float64(*v)),
            FireBinaryCell::Byte(v) => Ok(FireCell::Byte(*v)),
            FireBinaryCell::Bool(v) => Ok(FireCell::Bool(*v)),
            FireBinaryCell::Reference(v) => match self.reference(v) {
                Ok(v) => Ok(FireCell::Reference(v)),
                Err(e) => Err(e),
            },
        }
    }
    fn binded(&mut self, v: &FireBinaryBindedCell) -> Result<FireBindedCell, FireError> {
        match v {
            FireBinaryBindedCell::Mutable(v) => match self.cell(v) {
                Ok(v) => Ok(FireBinded::Mutable(v)),
                Err(e) => Err(e),
            },
            FireBinaryBindedCell::Immutable(v) => match self.cell(v) {
                Ok(v) => Ok(FireBinded::Immutable(v)),
                Err(e) => Err(e),
            },
        }
    }
    fn fields(
        &mut self,
        v: &[(String, FireBinaryBindedCell)],
    ) -> Result<HashMap<FireNamePoolPtr, FireBindedCell>, FireError> {
        let mut out = HashMap::new();
        for (name, value) in v {
            let n = self.env.ensure_pooled_name_ptr(name.clone());
            let value = match self.binded(value) {
                Ok(v) => v,
                Err(e) => return Err(e),
            };
            out.insert(n, value);
        }
        Ok(out)
    }
    fn typing(&mut self, v: &FireBinaryType) -> Result<FireType, FireError> {
        Ok(match v {
            FireBinaryType::Nil => FireType::Nil,
            FireBinaryType::Int => FireType::Int,
            FireBinaryType::Uint => FireType::Uint,
            FireBinaryType::Float32 => FireType::Float32,
            FireBinaryType::Float64 => FireType::Float64,
            FireBinaryType::Byte => FireType::Byte,
            FireBinaryType::Bool => FireType::Bool,
            FireBinaryType::String => FireType::String,
            FireBinaryType::Object => FireType::Object,
            FireBinaryType::Vector(v) => FireType::Vector(Box::new(match self.typing(v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            })),
            FireBinaryType::Type => FireType::Type,
            FireBinaryType::Module => FireType::Module,
            FireBinaryType::Function => FireType::Function,
            FireBinaryType::Operator => FireType::Operator,
            FireBinaryType::Thread => FireType::Thread,
            FireBinaryType::Any => FireType::Any,
            FireBinaryType::Custom(v) => FireType::Custom(FireCustomType {
                fields: match self.fields(v) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                },
            }),
        })
    }
    fn instruction(&mut self, i: &FireBinaryOpcode) -> Result<FireInstruction, FireError> {
        use FireBinaryOpcode as O;
        Ok(match i {
            O::PushConst(v) => FireInstruction::PushConst(*v),
            O::MakeImmutable => FireInstruction::MakeImmutable,
            O::PushLocal(v) => FireInstruction::PushLocal(*v),
            O::ReserveLocal(v) => FireInstruction::ReserveLocal(*v),
            O::StoreLocal(v) => FireInstruction::StoreLocal(*v),
            O::PushHeap(v) => FireInstruction::PushHeap(match self.reference(v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            O::PushHeapRef(v) => FireInstruction::PushHeapRef(match self.reference(v) {
                Ok(v) => v,
                Err(e) => return Err(e),
            }),
            O::StoreHeap => FireInstruction::StoreHeap,
            O::PushString(v) => {
                FireInstruction::PushString(self.env.ensure_pooled_name_ptr(v.clone()))
            }
            O::CreateEmptyObject => FireInstruction::CreateEmptyObject,
            O::CreateEmptyModule => FireInstruction::CreateEmptyModule,
            O::CreateVector(v) => FireInstruction::CreateVector(*v),
            O::CreateSuperType(v) => FireInstruction::CreateSuperType(*v),
            O::CreateVectorType => FireInstruction::CreateVectorType,
            O::CreateTypedObject => FireInstruction::CreateTypedObject,
            O::Convert => FireInstruction::Convert,
            O::Duplicate => FireInstruction::Duplicate,
            O::Pop => FireInstruction::Pop,
            O::Swap => FireInstruction::Swap,
            O::Add => FireInstruction::Add,
            O::Subtract => FireInstruction::Subtract,
            O::Multiply => FireInstruction::Multiply,
            O::Divide => FireInstruction::Divide,
            O::Power => FireInstruction::Power,
            O::Remainder => FireInstruction::Remainder,
            O::Negate => FireInstruction::Negate,
            O::Concat => FireInstruction::Concat,
            O::And => FireInstruction::And,
            O::Or => FireInstruction::Or,
            O::Not => FireInstruction::Not,
            O::Equals => FireInstruction::Equals,
            O::NotEquals => FireInstruction::NotEquals,
            O::GreaterThan => FireInstruction::GreaterThan,
            O::GreaterEqualsThan => FireInstruction::GreaterEqualsThan,
            O::LessThan => FireInstruction::LessThan,
            O::LessEqualsThan => FireInstruction::LessEqualsThan,
            O::OperationCall => FireInstruction::OperationCall,
            O::TryOperationCall => FireInstruction::TryOperationCall,
            O::FunctionCall(v) => FireInstruction::FunctionCall(*v),
            O::FunctionCallSpread(v) => FireInstruction::FunctionCallSpread(*v),
            O::TryFunctionCall(v) => FireInstruction::TryFunctionCall(*v),
            O::TryFunctionCallSpread(v) => FireInstruction::TryFunctionCallSpread(*v),
            O::GetIndex => FireInstruction::GetIndex,
            O::SetIndex => FireInstruction::SetIndex,
            O::GetAttribute(v) => {
                FireInstruction::GetAttribute(self.env.ensure_pooled_name_ptr(v.clone()))
            }
            O::SetAttribute(v) => {
                FireInstruction::SetAttribute(self.env.ensure_pooled_name_ptr(v.clone()))
            }
            O::GetMember(v) => {
                FireInstruction::GetMember(self.env.ensure_pooled_name_ptr(v.clone()))
            }
            O::SetMember(v) => {
                FireInstruction::SetMember(self.env.ensure_pooled_name_ptr(v.clone()))
            }
            O::Jump(v) => FireInstruction::Jump(*v),
            O::JumpIfTrue(v) => FireInstruction::JumpIfTrue(*v),
            O::JumpIfFalse(v) => FireInstruction::JumpIfFalse(*v),
            O::Return => FireInstruction::Return,
        })
    }
    fn code(
        &mut self,
        v: &FireBinaryBytecode,
    ) -> Result<
        (
            Vec<FireInstruction>,
            Vec<FirePosition>,
            Vec<FireValue>,
            Vec<FireHeapPtr>,
        ),
        FireError,
    > {
        let mut code = Vec::new();
        for i in &v.bytecode {
            code.push(match self.instruction(i) {
                Ok(v) => v,
                Err(e) => return Err(e),
            })
        }
        let mut consts = Vec::new();
        for x in &v.consts {
            consts.push(match self.value(x) {
                Ok(v) => v,
                Err(e) => return Err(e),
            })
        }
        let mut using = Vec::new();
        for x in &v.using_values {
            using.push(match self.reference(x) {
                Ok(v) => v,
                Err(e) => return Err(e),
            })
        }
        let positions = if v.positions.is_empty() {
            vec![FirePosition::new(0, 0, None); code.len()]
        } else {
            v.positions.clone()
        };
        Ok((code, positions, consts, using))
    }
    fn value(&mut self, v: &FireBinaryValue) -> Result<FireValue, FireError> {
        match v {
            FireBinaryValue::Cell(v) => match self.cell(v) {
                Ok(v) => Ok(FireValue::Cell(v)),
                Err(e) => Err(e),
            },
            FireBinaryValue::String(v) => Ok(FireValue::Box(FireBox::String(v.clone()))),
            FireBinaryValue::Object(v) => match self.fields(v) {
                Ok(v) => Ok(FireValue::Box(FireBox::Object(FireObject { fields: v }))),
                Err(e) => Err(e),
            },
            FireBinaryValue::Module(v) => match self.fields(v) {
                Ok(v) => Ok(FireValue::Box(FireBox::Module(FireModule { members: v }))),
                Err(e) => Err(e),
            },
            FireBinaryValue::Vector(v) => {
                let mut out = Vec::new();
                for x in v {
                    out.push(match self.binded(x) {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    })
                }
                Ok(FireValue::Box(FireBox::Vector(FireVector { values: out })))
            }
            FireBinaryValue::Type(v) => match self.typing(v) {
                Ok(v) => Ok(FireValue::Box(FireBox::Type(v))),
                Err(e) => Err(e),
            },
            FireBinaryValue::Function { code, params } => {
                let (code, positions, consts, using_values) = match self.code(code) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };
                Ok(FireValue::Box(FireBox::Function(FireFunction::Bytecode(
                    FireBytecodeFunction {
                        bytecode: code,
                        positions,
                        consts,
                        using_values,
                        params: params.clone(),
                    },
                ))))
            }
            FireBinaryValue::Operation(code) => {
                let (bytecode, positions, consts, using_values) = match self.code(code) {
                    Ok(v) => v,
                    Err(e) => return Err(e),
                };
                Ok(FireValue::Box(FireBox::Operation(FireOperation::Bytecode(
                    FireBytecodeOperation {
                        bytecode,
                        positions,
                        consts,
                        using_values,
                    },
                ))))
            }
        }
    }
}

pub fn fire_binary_to_unit(
    env: &mut FireEnv,
    file: &FireBinaryFile,
    using_unit: &FireUnit,
) -> Result<FireUnit, FireError> {
    match super::fire_binary_validate_file(file) {
        Ok(()) => {}
        Err(e) => return Err(e),
    }

    let mut ptrs = Vec::with_capacity(file.heap.len());

    for _ in &file.heap {
        ptrs.push(env.create_heap_value(FireValue::Cell(FireCell::Nil)));
    }

    let mut loader = Loader {
        env,
        ptrs,
        using: using_unit,
    };

    for item in &file.heap {
        let value = match loader.value(&item.value) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        let ptr = loader.ptrs[item.id.0 as usize];

        match loader.env.assign_heap(ptr, value) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
    }

    let mut globals = HashMap::new();

    for g in &file.globals {
        let name = loader.env.ensure_pooled_name_ptr(g.name.clone());

        let ptr = match loader.reference(&g.value) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        globals.insert(
            name,
            if g.mutable {
                FireBinded::Mutable(ptr)
            } else {
                FireBinded::Immutable(ptr)
            },
        );
    }

    let init = match &file.init {
        Some(v) => Some(match loader.reference(v) {
            Ok(v) => v,
            Err(e) => return Err(e),
        }),

        None => None,
    };

    match init {
        Some(v) => Ok(FireUnit::new(
            v,
            globals,
            HashMap::new(),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )),

        None => {
            let mut unit = FireUnit::library();

            for (n, v) in globals {
                unit.insert_global(n, v);
            }

            Ok(unit)
        }
    }
}

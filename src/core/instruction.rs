use crate::core::utils::*;

#[derive(Debug, Clone)]
pub enum FireInstruction {
    PushConst(usize),

    PushLocal(usize), // ...| ---> ...|v| , v := *<usize>
    ReserveLocal(usize),
    StoreLocal(usize), // ...|v| ---> ...| , *<usize> := v ; assignment: fails if the local is const
    BindLocal(usize), // ...|v| ---> ...| , *<usize> := v ; declaration: a new binding, even over a const

    PushHeap(FireHeapPtr),    // ...| ---> ...|v| , v := *<FireValuePtr>
    PushHeapRef(FireHeapPtr), // ...| ---> ...|ref|
    StoreHeap,                // ...|ref|v ---> ...| , *ref := v

    PushString(FireNamePoolPtr),

    CreateEmptyModule,
    CreateVector(usize),    // ...|v0|v1|...|vn| ---> ...|vector|
    CreateSuperType(usize), // creates a new type with usize supers (on stack)
    CreateMap(usize),       // ...|k0|v0|...|kn|vn| ---> ...|map| , n + 1 entries
    CreateTypedObject,

    Convert,

    Duplicate, // duplicate
    Pop,       // pop
    Swap,

    Add, // ...|v1|v2| ---> ...|v1+v2|
    Subtract,
    Multiply,
    Divide,
    Power,
    Remainder,
    Negate, // ...|v| ---> ...|-v|

    Concat, // ...|s1|s2| ---> ...|s1..s2|

    And,
    Or,

    Not,       // ...|true| ---> ...|false|
    Equals,    // ...|v1|v2| ---> ...| v1==v2 |
    NotEquals, // ...|v1|v2| ---> ...| v1!=v2 |
    GreaterThan,
    GreaterEqualsThan,
    LessThan,
    LessEqualsThan,

    OperationCall,
    TryOperationCall,

    FunctionCall(usize), // ...|func|p0..pn| ---> ...|ret?|
    FunctionCallSpread(usize),

    TryFunctionCall(usize), // ...|func|p0..pn| ---> ...|return|bool ok|
    TryFunctionCallSpread(usize),

    GetIndex,
    SetIndex,
    /// Fails if the value on top of the stack is frozen or a string; leaves it
    /// there. Runs before `x[i] += y` reads `x[i]`.
    CheckIndexTarget,

    GetAttribute(FireNamePoolPtr),
    SetAttribute(FireNamePoolPtr),
    SetConstAttribute(FireNamePoolPtr), // declares a const field: it can never be reassigned
    InitField(FireNamePoolPtr), // ...|object|v| ---> ...|object| , only a field the object's type declares

    GetMember(FireNamePoolPtr),
    SetMember(FireNamePoolPtr),
    SetConstMember(FireNamePoolPtr), // declares a const member: it can never be reassigned

    Jump(usize),
    JumpIfTrue(usize),
    JumpIfFalse(usize),

    // `for each`: the iterable lives in a hidden local, with a hidden position
    // and (for maps) the map version taken when the loop started.
    IterStart, // ...|iterable| ---> ...|iterable|version| , fails unless vector or map
    IterNext,  // ...|iterable|version|index| ---> ...|bool| , fails if a map gained/lost keys
    IterKey,   // ...|iterable|index| ---> ...|index or key|
    IterValue, // ...|iterable|index| ---> ...|value|

    Return, // ...|v| ---> returns v to frame
            // raise is rust side function
}

impl FireInstruction {
    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::PushConst(left), Self::PushConst(right))
            | (Self::PushLocal(left), Self::PushLocal(right))
            | (Self::ReserveLocal(left), Self::ReserveLocal(right))
            | (Self::StoreLocal(left), Self::StoreLocal(right))
            | (Self::BindLocal(left), Self::BindLocal(right))
            | (Self::CreateSuperType(left), Self::CreateSuperType(right))
            | (Self::CreateVector(left), Self::CreateVector(right))
            | (Self::CreateMap(left), Self::CreateMap(right))
            | (Self::FunctionCall(left), Self::FunctionCall(right))
            | (Self::TryFunctionCall(left), Self::TryFunctionCall(right))
            | (Self::Jump(left), Self::Jump(right))
            | (Self::JumpIfTrue(left), Self::JumpIfTrue(right))
            | (Self::JumpIfFalse(left), Self::JumpIfFalse(right)) => left == right,

            (Self::PushHeap(left), Self::PushHeap(right))
            | (Self::PushHeapRef(left), Self::PushHeapRef(right)) => left == right,

            (Self::PushString(left), Self::PushString(right))
            | (Self::GetAttribute(left), Self::GetAttribute(right))
            | (Self::SetAttribute(left), Self::SetAttribute(right))
            | (Self::SetConstAttribute(left), Self::SetConstAttribute(right))
            | (Self::InitField(left), Self::InitField(right))
            | (Self::GetMember(left), Self::GetMember(right))
            | (Self::SetMember(left), Self::SetMember(right))
            | (Self::SetConstMember(left), Self::SetConstMember(right)) => left == right,

            _ => std::mem::discriminant(self) == std::mem::discriminant(rhs),
        }
    }
}

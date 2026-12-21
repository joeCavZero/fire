use crate::core::utils::*;

#[derive(Debug, Clone)]
pub enum FireInstruction {
    PushConst(usize),
    MakeImmutable,

    PushLocal(usize), // ...| ---> ...|v| , v := *<usize>
    ReserveLocal(usize),
    StoreLocal(usize), // ...|v| ---> ...| , *<usize> := v

    PushHeap(FireHeapPtr),    // ...| ---> ...|v| , v := *<FireValuePtr>
    PushHeapRef(FireHeapPtr), // ...| ---> ...|ref|
    StoreHeap,                // ...|ref|v ---> ...| , *ref := v

    PushString(FireNamePoolPtr),

    CreateEmptyModule,
    CreateVector(usize),    // ...|v0|v1|...|vn| ---> ...|vector|
    CreateSuperType(usize), // creates a new type with usize supers (on stack)
    CreateVectorType,       // ...|type| ---> ...|type[]| , fails when the value is not a type
    CreateMap(usize),       // ...|k0|v0|...|kn|vn| ---> ...|map| , n + 1 entries
    CreateMapType,          // ...|K|V| ---> ...|map(K, V)| , fails when K or V is not a type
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

    GetAttribute(FireNamePoolPtr),
    SetAttribute(FireNamePoolPtr),

    GetMember(FireNamePoolPtr),
    SetMember(FireNamePoolPtr),

    Jump(usize),
    JumpIfTrue(usize),
    JumpIfFalse(usize),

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
            | (Self::GetMember(left), Self::GetMember(right))
            | (Self::SetMember(left), Self::SetMember(right)) => left == right,

            _ => std::mem::discriminant(self) == std::mem::discriminant(rhs),
        }
    }
}

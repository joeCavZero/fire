use crate::core::*;
use crate::lexer::*;
use std::iter::Peekable;
use std::slice::Iter;

pub type FirePeekablePositionedToken<'a> = Peekable<Iter<'a, FirePositionedToken>>;

pub type FirePositionedAST = FirePositioned<FireAST>;
pub type FirePositionedStatement = FirePositioned<FireStatement>;
pub type FirePositionedExpression = FirePositioned<FireExpression>;
pub type FirePositionedTypeExpression = FirePositioned<FireTypeExpression>;

pub type FirePositionedVariableDeclaration = FirePositioned<FireVariableDeclaration>;
pub type FirePositionedAsDeclaration = FirePositioned<FireAsDeclaration>;
pub type FirePositionedFunctionDeclaration = FirePositioned<FireFunctionDeclaration>;
pub type FirePositionedTypeDeclaration = FirePositioned<FireTypeDeclaration>;
pub type FirePositionedModuleDeclaration = FirePositioned<FireModuleDeclaration>;
pub type FirePositionedOperationDeclaration = FirePositioned<FireOperationDeclaration>;

pub type FirePositionedFunctionParam = FirePositioned<FireFunctionParam>;

pub type FirePositionedLiteral = FirePositioned<FireLiteral>;

pub type FirePositionedFunctionCallArg = FirePositioned<FireFunctionCallArg>;

#[derive(Debug, Clone)]
pub enum FireAST {
    Program(Vec<FireBindedDeclaration>),
    Script(Vec<FirePositionedStatement>),
}

#[derive(Debug, Clone)]
pub enum FireDeclaration {
    Var(FirePositionedVariableDeclaration),
    As(FirePositionedAsDeclaration),
    Function(FirePositionedFunctionDeclaration),
    Type(FirePositionedTypeDeclaration),
    Module(FirePositionedModuleDeclaration),
    Operation(FirePositionedOperationDeclaration),
}

pub type FireBindedDeclaration = FireBinded<FireDeclaration>;

#[derive(Debug, Clone)]
pub enum FireStatement {
    Block(Vec<FirePositionedStatement>),

    Declaration(FireBindedDeclaration),

    Return(Option<FirePositionedExpression>),

    If(FireIfStatement),
    Match(FireMatchStatement),
    While(FireWhileStatement),
    For(FireForStatement),
    Loop(Vec<FirePositionedStatement>),

    Break,
    Continue,

    Assign(FireAssignStatement),
    Expression(FirePositionedExpression),
}

#[derive(Debug, Clone)]
pub enum FireAssignStatement {
    Assign {
        target: FirePositionedExpression,
        value: FirePositionedExpression,
    },
    AddAssign {
        target: FirePositionedExpression,
        value: FirePositionedExpression,
    },
    SubtractAssign {
        target: FirePositionedExpression,
        value: FirePositionedExpression,
    },
    MultiplyAssign {
        target: FirePositionedExpression,
        value: FirePositionedExpression,
    },
    DivideAssign {
        target: FirePositionedExpression,
        value: FirePositionedExpression,
    },
    PowerAssign {
        target: FirePositionedExpression,
        value: FirePositionedExpression,
    },
    RemainderAssign {
        target: FirePositionedExpression,
        value: FirePositionedExpression,
    },
}

#[derive(Debug, Clone)]
pub enum FireExpression {
    Literal(FirePositionedLiteral),

    Identifier(FirePositioned<String>),
    Type(FirePositionedTypeExpression),

    Unary {
        operator: FireUnaryOperator,
        value: Box<FirePositionedExpression>,
    },

    Binary {
        left: Box<FirePositionedExpression>,
        operator: FireBinaryOperator,
        right: Box<FirePositionedExpression>,
    },

    FuncCall(FireFuncCallExpression),
    MethodCall(FireMethodCallExpression),

    AttributeAccess(FireAttributeAccessExpression), // dot access
    MemberAccess(FireMemberAccessExpression),       // colon access
    Index(FireIndexExpression),

    ObjectConstruction(FireObjectConstructionExpression),

    OperationCall {
        left: Box<FirePositionedExpression>,
        operation: Box<FirePositionedExpression>,
        right: Box<FirePositionedExpression>,
    },

    Try {
        value: Box<FirePositionedExpression>,
        elsing: Option<Box<FirePositionedExpression>>,
    },
}

#[derive(Debug, Clone)]
pub enum FireLiteral {
    Nil,

    Int(isize),
    Uint(usize),
    Byte(u8),

    Float32(f32),
    Float64(f64),

    Bool(bool),
    String(String),

    Type(FireTypeLiteral),
    Function(FireFunctionLiteral),
    Module(FireModuleLiteral),
    Vector(Vec<FirePositionedExpression>),
    Operation(FireOperationLiteral),
    Object(Vec<FireObjectFieldLiteral>),
}

#[derive(Debug, Clone)]
pub struct FireVariableDeclaration {
    pub name: FirePositioned<String>,
    pub type_hint: Option<FirePositionedTypeExpression>,
    pub value: Option<FirePositionedExpression>,
}

#[derive(Debug, Clone)]
pub struct FireAsDeclaration {
    pub name: FirePositioned<String>,
    pub type_hint: Option<FirePositionedTypeExpression>,
    pub value: FirePositionedExpression,
}

#[derive(Debug, Clone)]
pub struct FireFunctionDeclaration {
    pub name: FirePositioned<String>,
    pub params: Vec<FirePositionedFunctionParam>,
    pub return_type: Option<FirePositionedTypeExpression>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireFunctionParam {
    pub name: FirePositioned<String>,
    pub type_hint: Option<FirePositionedTypeExpression>,
    pub variadic: bool,
}

#[derive(Debug, Clone)]
pub struct FireFunctionCallArg {
    pub expression: FirePositionedExpression,
    pub variadic: bool,
}

#[derive(Debug, Clone)]
pub struct FireTypeDeclaration {
    pub name: FirePositioned<String>,
    pub value: Option<FirePositionedTypeExpression>,
    pub supers: Vec<FirePositionedExpression>,
    pub fields: Vec<FireBinded<FirePositionedVariableDeclaration>>,
    pub functions: Vec<FireBinded<FirePositionedFunctionDeclaration>>,
}

#[derive(Debug, Clone)]
pub struct FireModuleDeclaration {
    pub name: FirePositioned<String>,
    pub body: Vec<FireBindedDeclaration>,
}

#[derive(Debug, Clone)]
pub struct FireOperationDeclaration {
    pub name: FirePositioned<String>,
    pub params: Vec<FirePositionedFunctionParam>,
    pub return_type: Option<FirePositionedTypeExpression>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireIfStatement {
    pub condition: FirePositionedExpression,
    pub then_branch: Vec<FirePositionedStatement>,
    pub else_branch: Option<Vec<FirePositionedStatement>>,
}

#[derive(Debug, Clone)]
pub struct FireMatchStatement {
    pub value: FirePositionedExpression,
    pub arms: Vec<FireMatchArm>,
    pub elsing: Option<Vec<FirePositionedStatement>>,
}

#[derive(Debug, Clone)]
pub struct FireMatchArm {
    pub pattern: FirePositionedExpression,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireWhileStatement {
    pub condition: FirePositionedExpression,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireForStatement {
    pub initializer: Option<Box<FirePositionedStatement>>,
    pub condition: Option<FirePositionedExpression>,
    pub increment: Option<Box<FirePositionedStatement>>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireFuncCallExpression {
    pub function: Box<FirePositionedExpression>,
    pub args: Vec<FirePositionedFunctionCallArg>,
}

#[derive(Debug, Clone)]
pub struct FireMethodCallExpression {
    pub object: Box<FirePositionedExpression>,
    pub method: FirePositioned<String>,
    pub args: Vec<FirePositionedFunctionCallArg>,
}

#[derive(Debug, Clone)]
pub struct FireAttributeAccessExpression {
    pub object: Box<FirePositionedExpression>,
    pub name: FirePositioned<String>,
}

#[derive(Debug, Clone)]
pub struct FireMemberAccessExpression {
    pub object: Box<FirePositionedExpression>,
    pub name: FirePositioned<String>,
}

#[derive(Debug, Clone)]
pub struct FireIndexExpression {
    pub object: Box<FirePositionedExpression>,
    pub index: Box<FirePositionedExpression>,
}

#[derive(Debug, Clone)]
pub struct FireObjectConstructionExpression {
    pub object_type: Box<FirePositionedExpression>,
    pub fields: Vec<FireObjectFieldLiteral>,
}

#[derive(Debug, Clone)]
pub enum FireUnaryOperator {
    Negate,
    Not,
}

#[derive(Debug, Clone)]
pub enum FireBinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Remainder,

    Concat,

    ShortCircuitAnd,
    ShortCircuitOr,
    NonShortCircuitAnd,
    NonShortCircuitOr,

    Equals,
    NotEquals,
    GreaterThan,
    GreaterEqualsThan,
    LessThan,
    LessEqualsThan,

    As,
}

#[derive(Debug, Clone)]
pub enum FireTypeExpression {
    Nil,
    Int,
    Uint,
    Float32,
    Float64,
    Byte,
    Bool,
    String,

    Object,
    Vector(Box<FirePositionedTypeExpression>),

    Type,
    Module,
    Function,
    Operation,
    Thread,
    Any,

    Custom(Box<FirePositionedExpression>),
    TypeLiteral(FireTypeLiteral),
}

#[derive(Debug, Clone)]
pub struct FireTypeLiteral {
    pub supers: Vec<FirePositionedExpression>,
    pub fields: Vec<FireBinded<FirePositionedVariableDeclaration>>,
    pub functions: Vec<FireBinded<FirePositionedFunctionDeclaration>>,
}

#[derive(Debug, Clone)]
pub struct FireFunctionLiteral {
    pub params: Vec<FirePositionedFunctionParam>,
    pub return_type: Option<FirePositionedTypeExpression>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireModuleLiteral {
    pub body: Vec<FireBindedDeclaration>,
}

#[derive(Debug, Clone)]
pub struct FireOperationLiteral {
    pub params: Vec<FirePositionedFunctionParam>,
    pub return_type: Option<FirePositionedTypeExpression>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireObjectFieldLiteral {
    pub name: FirePositioned<String>,
    pub value: FirePositionedExpression,
}

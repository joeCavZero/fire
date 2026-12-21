use crate::core::*;
use crate::lexer::*;
use std::iter::Peekable;
use std::slice::Iter;

pub type FirePeekablePositionedToken<'a> = Peekable<Iter<'a, FirePositionedToken>>;

pub type FirePositionedAST = FirePositioned<FireAST>;
pub type FirePositionedStatement = FirePositioned<FireStatement>;
pub type FirePositionedExpression = FirePositioned<FireExpression>;
pub type FirePositionedTypeExpression = FirePositioned<FireTypeExpression>;
pub type FirePositionedTypeHint = FirePositioned<FireTypeHint>;

pub type FirePositionedVariableDeclaration = FirePositioned<FireVariableDeclaration>;
pub type FirePositionedVariablesDeclaration = FirePositioned<FireVariablesDeclaration>;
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
    /// `var a, b = x, y;`, `const a = x;` and the `x as a, b;` sugar.
    Var(FirePositionedVariablesDeclaration),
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
    ForEach(FireForEachStatement),
    Loop(Vec<FirePositionedStatement>),

    Break,
    Continue,

    Assign(FireAssignStatement),
    Expression(FirePositionedExpression),
}

/// `a, b = x, y;` or `a, b += x, y;`. Every value is evaluated, left to right,
/// before any target is assigned. A plain `=` may have fewer values than
/// targets (the remaining targets receive nil); compound assignments need
/// exactly one value per target.
#[derive(Debug, Clone)]
pub struct FireAssignStatement {
    pub operator: FireAssignOperator,
    pub targets: Vec<FirePositionedExpression>,
    pub values: Vec<FirePositionedExpression>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireAssignOperator {
    Assign,
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Remainder,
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

    /// `a < b <= c`: two or more ordering comparisons (`<`, `<=`, `>`, `>=`,
    /// in any combination; `==` and `!=` never chain). Means
    /// `a < b & b <= c`: every operand is
    /// evaluated once, left to right, and every comparison is performed
    /// (`&` does not short-circuit). `operators.len() + 1 == operands.len()`.
    ComparisonChain {
        operands: Vec<FirePositionedExpression>,
        operators: Vec<FireBinaryOperator>,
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
    /// `{k = v, ...}`: a map. Keys are expressions (`{k = 1}` uses the value
    /// of `k`; a text key is written `{"k" = 1}`). `{}` is the empty map.
    Map(Vec<FireMapEntryLiteral>),
}

#[derive(Debug, Clone)]
pub struct FireVariableDeclaration {
    pub name: FirePositioned<String>,
    pub type_hint: Option<FirePositionedTypeHint>,
    pub value: Option<FirePositionedExpression>,
}

/// A variable list declaration. Every value is evaluated, left to right, before
/// any name is bound, so `var a, b = b, a;` reads the outer `a` and `b`.
/// Names without a value are bound to nil; there are never more values than
/// names (the parser rejects that).
#[derive(Debug, Clone)]
pub struct FireVariablesDeclaration {
    pub names: Vec<FireVariableName>,
    pub values: Vec<FirePositionedExpression>,
    /// Written as the `expr as name, ...;` sugar. Such a name may not shadow a
    /// type visible in scope: `p as Point;` is almost always a conversion
    /// written as a statement.
    pub from_as: bool,
}

#[derive(Debug, Clone)]
pub struct FireVariableName {
    pub name: FirePositioned<String>,
    pub type_hint: Option<FirePositionedTypeHint>,
}

impl FireVariablesDeclaration {
    /// One name and at most one value: no temporaries are needed to keep the
    /// "evaluate everything first" rule.
    pub fn is_single(&self) -> bool {
        self.names.len() == 1 && self.values.len() <= 1
    }

    pub fn value_at(&self, index: usize) -> Option<&FirePositionedExpression> {
        self.values.get(index)
    }
}

#[derive(Debug, Clone)]
pub struct FireFunctionDeclaration {
    pub name: FirePositioned<String>,
    pub params: Vec<FirePositionedFunctionParam>,
    pub return_type: Option<FirePositionedTypeHint>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireFunctionParam {
    pub name: FirePositioned<String>,
    pub type_hint: Option<FirePositionedTypeHint>,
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
    pub return_type: Option<FirePositionedTypeHint>,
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

/// `for each v in xs { }` / `for each i, v in xs { }`: sugar for a classic
/// `for` over a vector (positions are indices) or a map (positions are keys, in
/// insertion order). `iterable` is evaluated once; the loop variables are
/// const in the body.
#[derive(Debug, Clone)]
pub struct FireForEachStatement {
    /// The index or key, when two names are given.
    pub position_name: Option<FireVariableName>,
    pub value_name: FireVariableName,
    pub iterable: FirePositionedExpression,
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
    /// `vec`: any vector (opaque at runtime).
    Vector,
    /// `map`: any map (opaque at runtime).
    Map,

    Type,
    Module,
    Function,
    Operation,
    Thread,
    Any,

    Custom(Box<FirePositionedExpression>),
    TypeLiteral(FireTypeLiteral),
}

/// A type hint (`var x: T`, `func(a: T) -> T`). Hints are never checked at
/// runtime; they only document intent, so they can say more than a runtime
/// type: unions and item types of vectors and maps.
#[derive(Debug, Clone)]
pub enum FireTypeHint {
    /// One type: `int`, `Point`, `geo:Point`, `func`, plain `vec`, plain `map`...
    Type(FireTypeExpression),
    /// `A|B|C`
    Union(Vec<FirePositionedTypeHint>),
    /// `vec[T]`
    Vector(Box<FirePositionedTypeHint>),
    /// `map[K -> V]`
    Map(Box<FirePositionedTypeHint>, Box<FirePositionedTypeHint>),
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
    pub return_type: Option<FirePositionedTypeHint>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireModuleLiteral {
    pub body: Vec<FireBindedDeclaration>,
}

#[derive(Debug, Clone)]
pub struct FireOperationLiteral {
    pub params: Vec<FirePositionedFunctionParam>,
    pub return_type: Option<FirePositionedTypeHint>,
    pub body: Vec<FirePositionedStatement>,
}

#[derive(Debug, Clone)]
pub struct FireMapEntryLiteral {
    pub key: FirePositionedExpression,
    pub value: FirePositionedExpression,
}

/// A field of a type construction (`Point:{x = 1}`): the name is a field name,
/// never an expression.
#[derive(Debug, Clone)]
pub struct FireObjectFieldLiteral {
    pub name: FirePositioned<String>,
    pub value: FirePositionedExpression,
}

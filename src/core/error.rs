use crate::core::cell::*;
use crate::core::diagnostic::*;
use crate::core::instruction::*;
use crate::core::position::*;
use crate::core::typing::*;
use crate::core::utils::*;
use crate::core::value::*;
use crate::lexer::token::*;

#[derive(Debug, Clone)]
pub enum FireError {
    /// One compile-time error (every lexer and parser error, and a single
    /// generator error), ready for a host to render.
    Diagnostic(FireDiagnostic),

    /// Several independent compile-time errors, without duplicates.
    Diagnostics(Vec<FireDiagnostic>),

    Stack(Vec<FireError>),

    Position(FirePosition),

    PositionedMessage {
        message: String,
        position: FirePosition,
    },

    PositionedError {
        error: Box<FireError>,
        position: FirePosition,
    },

    // ======================
    // Erros gerais
    // ======================
    InternalError(String),

    NotImplemented(String),

    InvalidState(String),

    // ======================
    // Erros de nome / escopo
    // ======================
    NameNotFound(FireNamePoolPtr),

    NameAlreadyDefined(FireNamePoolPtr),

    LocalNotFound(usize),

    GlobalNotFound(FireNamePoolPtr),

    AttributeNotFound(FireNamePoolPtr),

    AttributeAlreadyDefined(FireNamePoolPtr),

    // ======================
    // Erros de heap / referência
    // ======================
    HeapValueNotFound(FireHeapPtr),

    InvalidReference(FireHeapPtr),

    ExpectedReference,

    DanglingReference(FireHeapPtr),

    // ======================
    // Erros de mutabilidade / estado
    // ======================
    CannotAssignImmutable,

    /// An assignment to a field or member declared const.
    CannotMutateImmutable,

    /// A change to a frozen vector, map or object (`FireEnv::freeze`), or to a
    /// string. The message names the kind: "cannot modify a frozen vector",
    /// "strings are immutable: build a new one with '..'".
    FrozenValue(String),

    CannotReadUninitialized,

    CannotAssignUninitialized,

    ExpectedInitialized,

    ExpectedMutable,

    ExpectedImmutable,

    // ======================
    // Erros de tipo
    // ======================
    TypeMismatch {
        expected: String,
        found: String,
    },

    InvalidConversion {
        from: FireValue,
        to: FireType,
    },

    CannotInferType,

    ExpectedType,

    ExpectedValue,

    ExpectedFunction,

    ExpectedThread,

    ExpectedObject,

    ExpectedVector,

    ExpectedModule,

    ExpectedOperation,

    ExpectedNumber,

    // ======================
    // Erros de operação
    // ======================
    InvalidUnaryOperation {
        operator: String,
        operand: String,
    },

    InvalidBinaryOperationCell {
        operator: String,
        left: FireCell,
        right: FireCell,
    },

    InvalidBinaryOperationValue {
        operator: String,
        left: FireValue,
        right: FireValue,
    },

    /// An integer division or remainder by zero, or a float division or
    /// remainder by zero (`1 / 0`, `1.0 % 0.0`). The message names the
    /// operation and the type.
    DivisionByZero(String),

    /// Operands of two different types where Fire would have to convert one
    /// of them implicitly (`1 + 1.5`, `1 < 1.5`, `1 == 1u`). Conversion is
    /// only explicit, with `as`.
    NoImplicitConversion(String),

    /// A built-in operator applied to values it does not support and no
    /// custom operation handles them (`"a" + "b"`, `1 & 2`).
    UnsupportedOperation(String),

    ArithmeticOverflow,

    /// An arithmetic result that does not fit in the operands' type
    /// (`255b + 1b`, `0u - 1u`). The message names the operation and the type.
    NumericOverflow(String),

    /// A program-mode global `var` / `const` read before its initializer ran
    /// (`var x = y; var y = 1;`). The message names the global.
    UsedBeforeInitialized(String),

    ArithmeticUnderflow,

    NegativeUnsignedResult,

    // ======================
    // Erros de índice
    // ======================
    IndexOutOfBounds {
        index: usize,
        len: usize,
    },

    InvalidIndexTypeValue(FireValue),

    CannotIndexValue(String),

    CannotSetIndex(String),

    /// Reading a key that is not in a map (`m["missing"]`); check with `has`.
    KeyNotFound(String),

    /// A value that cannot be a map key (float, nil, reference...).
    InvalidMapKey(String),

    /// The same key written twice in one map literal (`{"a" = 1, "a" = 2}`).
    DuplicateMapKey(String),

    /// `for each` over a value that is not a vector or a map, or over a map
    /// whose keys changed during the loop.
    InvalidIteration(String),

    /// A type construction (`T:{z = 1}`) setting a field `T` does not declare.
    UnknownField(String),

    // ======================
    // Erros de chamada
    // ======================
    WrongArgumentCount {
        expected: usize,
        found: usize,
    },

    TooManyArguments {
        expected: usize,
        found: usize,
    },

    CannotCallValue(String),

    ReturnOutsideFunction,

    MissingReturnValue,

    // ======================
    // Erros de stack / frame / runtime
    // ======================
    StackUnderflow,

    StackOverflow,

    /// The run executed as many instructions as `FireEnv::set_max_steps` allows.
    /// No `try` handles it.
    StepLimit,

    EmptyStack,

    FrameNotFound,

    EmptyFrameStack,

    InvalidFrame,

    ProgramCounterOutOfBounds {
        pc: usize,
        len: usize,
    },

    InstructionExpectedConstant,

    InvalidInstruction(FireInstruction),

    ThreadNotFound(FireHeapPtr),

    CurrentThreadNotFound,

    // ======================
    // Erros de parsing / compilação
    // ======================
    SyntaxError(String),

    UnexpectedToken(FireToken),

    ExpectedToken {
        expected: String,
        found: String,
    },

    InvalidAssignmentTarget,

    InvalidLValue,

    BreakOutsideLoop,

    ContinueOutsideLoop,

    RaiseOutsideTry,

    // ======================
    // Erros de usuário
    // ======================
    Raised(Box<FireError>),
    UserError(Vec<FireValue>),
}

impl FireError {
    /// A syntax error: a short `message`, what was expected and found in
    /// `detail`, and where.
    pub fn syntax(
        message: impl Into<String>,
        detail: Option<String>,
        position: Option<FirePosition>,
    ) -> Self {
        Self::Diagnostic(FireDiagnostic::new(
            FireDiagnosticKind::Syntax,
            message,
            detail,
            position,
        ))
    }

    /// A semantic (generator) error with an explanation in `detail`.
    pub fn semantic(
        message: impl Into<String>,
        detail: Option<String>,
        position: Option<FirePosition>,
    ) -> Self {
        Self::Diagnostic(FireDiagnostic::new(
            FireDiagnosticKind::Semantic,
            message,
            detail,
            position,
        ))
    }

    /// The compile-time diagnostics this error carries: one for
    /// `Diagnostic`, all of them for `Diagnostics`, none for a runtime error.
    pub fn diagnostics(&self) -> &[FireDiagnostic] {
        match self {
            Self::Diagnostic(diagnostic) => std::slice::from_ref(diagnostic),
            Self::Diagnostics(diagnostics) => diagnostics,
            _ => &[],
        }
    }

    /// Whether this error, or one it wraps, is a change to a frozen value or a
    /// string.
    pub fn is_frozen_value(&self) -> bool {
        match self {
            Self::FrozenValue(_) => true,
            Self::Stack(errors) => errors.iter().any(Self::is_frozen_value),
            Self::PositionedError { error, .. } | Self::Raised(error) => error.is_frozen_value(),
            _ => false,
        }
    }

    /// Whether this error, or one it wraps, is the end of a run by the limit of
    /// `FireEnv::set_max_steps`.
    pub fn is_step_limit(&self) -> bool {
        match self {
            Self::StepLimit => true,
            Self::Stack(errors) => errors.iter().any(Self::is_step_limit),
            Self::PositionedError { error, .. } | Self::Raised(error) => error.is_step_limit(),
            _ => false,
        }
    }

    pub fn push(self, e: FireError) -> Self {
        match self {
            Self::Stack(mut s) => {
                s.push(e);
                return Self::Stack(s);
            }
            _ => {
                return Self::Stack(vec![self, e]);
            }
        }
    }

    pub fn new_position(position: FirePosition) -> Self {
        Self::Position(position)
    }

    pub fn new_positioned_message(message: String, position: FirePosition) -> Self {
        Self::PositionedMessage {
            message: message,
            position: position,
        }
    }

    pub fn new_positioned_error(error: FireError, position: FirePosition) -> Self {
        Self::PositionedError {
            error: Box::new(error),
            position: position,
        }
    }

    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Stack(left), Self::Stack(right)) => {
                left.len() == right.len() && left.iter().zip(right.iter()).all(|(a, b)| a.equals(b))
            }

            (Self::Position(left), Self::Position(right)) => left.equals(right),

            (
                Self::PositionedMessage {
                    message: left_message,
                    position: left_position,
                },
                Self::PositionedMessage {
                    message: right_message,
                    position: right_position,
                },
            ) => left_message == right_message && left_position.equals(right_position),

            (
                Self::PositionedError {
                    error: left_error,
                    position: left_position,
                },
                Self::PositionedError {
                    error: right_error,
                    position: right_position,
                },
            ) => left_error.equals(right_error) && left_position.equals(right_position),

            (Self::Diagnostic(left), Self::Diagnostic(right)) => left.same_as(right),

            (Self::Diagnostics(left), Self::Diagnostics(right)) => {
                left.len() == right.len()
                    && left.iter().zip(right.iter()).all(|(a, b)| a.same_as(b))
            }

            _ => false,
        }
    }
}

impl std::fmt::Display for FireError {
    /// Diagnostics as `line:column: message: detail`, one per line; other
    /// errors with their Rust representation.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Diagnostic(diagnostic) => write!(f, "{}", diagnostic),
            Self::Diagnostics(diagnostics) => {
                for (i, diagnostic) in diagnostics.iter().enumerate() {
                    if i > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{}", diagnostic)?;
                }
                Ok(())
            }
            other => write!(f, "{:?}", other),
        }
    }
}

impl std::error::Error for FireError {}

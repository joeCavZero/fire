use std::rc::Rc;

use crate::core::cell::*;
use crate::core::context::*;
use crate::core::error::*;
use crate::core::instruction::*;
use crate::core::position::*;
use crate::core::utils::*;
use crate::core::value::*;

#[derive(Debug, Clone)]
pub enum FireFunction {
    Bytecode(FireBytecodeFunction),
    Native(FireNativeFunction),
}

#[derive(Debug, Clone)]
pub struct FireBytecodeFunction {
    pub bytecode: Vec<FireInstruction>,
    pub positions: Vec<FirePosition>,
    pub consts: Vec<FireValue>,
    pub using_values: Vec<FireHeapPtr>,

    pub params: FireBytecodeFunctionParams,
}

#[derive(Debug, Clone)]
pub enum FireBytecodeFunctionParams {
    Fixed(usize),
    Variadic(usize),
}

impl FireBytecodeFunctionParams {
    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Fixed(left), Self::Fixed(right)) => left == right,
            (Self::Variadic(left), Self::Variadic(right)) => left == right,
            _ => false,
        }
    }
}

impl FireFunction {
    pub fn new_native<F>(f: F) -> Self
    where
        F: Fn(&mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError> + 'static,
    {
        Self::Native(FireNativeFunction { call: Rc::new(f) })
    }

    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Bytecode(left), Self::Bytecode(right)) => left.equals(right),
            (Self::Native(_left), Self::Native(_right)) => false,
            _ => false,
        }
    }
}

impl FireBytecodeFunction {
    pub fn equals(&self, rhs: &Self) -> bool {
        self.bytecode.len() == rhs.bytecode.len()
            && self
                .bytecode
                .iter()
                .zip(&rhs.bytecode)
                .all(|(left, right)| left.equals(right))
            && self.consts.len() == rhs.consts.len()
            && self
                .consts
                .iter()
                .zip(&rhs.consts)
                .all(|(left, right)| left.equals(right))
            && self.using_values.len() == rhs.using_values.len()
            && self
                .using_values
                .iter()
                .zip(&rhs.using_values)
                .all(|(left, right)| left == right)
            && self.params.equals(&rhs.params)
    }
}

#[derive(Clone)]
pub struct FireNativeFunction {
    pub call: Rc<dyn Fn(&mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError>>,
}

impl FireNativeFunction {
    pub fn call(
        &self,
        ctx: &mut FireNativeFunctionCallContext,
    ) -> Result<FireBindedCell, FireError> {
        (self.call)(ctx)
    }
}

impl std::fmt::Debug for FireNativeFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FireNativeFunction").finish()
    }
}

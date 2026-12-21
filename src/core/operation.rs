use std::rc::Rc;

use crate::core::FireNativeOperationCallContext;
use crate::core::cell::*;
use crate::core::error::*;
use crate::core::instruction::*;
use crate::core::position::*;
use crate::core::utils::*;
use crate::core::value::*;

#[derive(Debug, Clone)]
pub enum FireOperation {
    Bytecode(FireBytecodeOperation),
    Native(FireNativeOperation),
}

#[derive(Debug, Clone)]
pub struct FireBytecodeOperation {
    pub bytecode: Vec<FireInstruction>,
    pub positions: Vec<FirePosition>,
    pub consts: Vec<FireValue>,
    pub using_values: Vec<FireHeapPtr>,
}

impl FireOperation {
    pub fn new_native<F>(f: F) -> Self
    where
        F: Fn(&mut FireNativeOperationCallContext) -> Result<FireBindedCell, FireError> + 'static,
    {
        Self::Native(FireNativeOperation { call: Rc::new(f) })
    }

    pub fn equals(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Bytecode(left), Self::Bytecode(right)) => left.equals(right),
            (Self::Native(_left), Self::Native(_right)) => false,
            _ => false,
        }
    }
}

impl FireBytecodeOperation {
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
    }
}

#[derive(Clone)]
pub struct FireNativeOperation {
    pub call: Rc<dyn Fn(&mut FireNativeOperationCallContext) -> Result<FireBindedCell, FireError>>,
}

impl FireNativeOperation {
    pub fn call(
        &self,
        ctx: &mut FireNativeOperationCallContext,
    ) -> Result<FireBindedCell, FireError> {
        (self.call)(ctx)
    }
}

impl std::fmt::Debug for FireNativeOperation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FireNativeOperation").finish()
    }
}

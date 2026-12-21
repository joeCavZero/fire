use std::time::Instant;

use crate::core::cell::*;
use crate::core::error::*;
use crate::core::frame::*;
use crate::core::utils::*;

#[derive(Debug, Clone)]
pub enum FireThreadState {
    Running,
    Finished,
    Paused,
    Waiting(FireHeapPtr),
    Cancelled,
    Failed,
    Sleeping(Instant),
}

#[derive(Debug, Clone)]
pub enum FireThreadResult {
    Pending,
    Returned(FireBindedCell),
    Failed(Box<FireError>),
}

#[derive(Debug, Clone)]
pub struct FireThread {
    pub state: FireThreadState,
    pub stack: Vec<FireBindedCell>,
    pub frames: Vec<FireFrame>,
    pub result: FireThreadResult,
    pub quantum: usize,
    /// One entry per native call into Fire code (`call_function_sync`) in
    /// progress: the number of frames that belong to the code outside it. An
    /// error raised inside the nested call is only recovered by a `try` frame
    /// above the innermost floor; otherwise it goes back to the native
    /// function as a normal error.
    pub native_call_floors: Vec<usize>,
}

impl FireThread {
    pub fn new(
        function: FireHeapPtr,
        base: usize,
        params: Vec<FireBindedCell>,
        state: FireThreadState,
    ) -> Self {
        let mut frames = Vec::new();

        frames.push(FireFrame::new(function, base, params.len()));

        let mut thread = FireThread {
            state,
            stack: Vec::new(),
            frames,
            result: FireThreadResult::Pending,
            quantum: 1,
            native_call_floors: Vec::new(),
        };

        for p in &params {
            thread.stack.push(p.clone());
        }

        thread
    }

    pub fn equals(&self, rhs: &Self) -> bool {
        self.stack.len() == rhs.stack.len()
            && self
                .stack
                .iter()
                .zip(&rhs.stack)
                .all(|(left, right)| left.equals(right))
            && self.frames.len() == rhs.frames.len()
            && self
                .frames
                .iter()
                .zip(&rhs.frames)
                .all(|(left, right)| left.equals(right))
    }
}

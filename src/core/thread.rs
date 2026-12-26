use crate::core::cell::*;
use crate::core::clock::*;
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
    Sleeping(FireInstant),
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
    /// The native function being called asked to wait (`wait_for_thread` or
    /// `wait_for_resource`): its frame stays, and it is called again when the
    /// thread wakes up.
    pub repeat_native_call: bool,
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
            repeat_native_call: false,
        };

        for p in &params {
            thread.stack.push(p.clone());
        }

        thread
    }

    /// Ends the thread with `error`. It never runs again, so it does not keep
    /// alive what its calls were using.
    pub(crate) fn fail(&mut self, error: FireError) {
        self.frames = Vec::new();
        self.stack = Vec::new();
        self.result = FireThreadResult::Failed(Box::new(error));
        self.state = FireThreadState::Failed;
    }

    /// How many of the first frames belong to the code outside the innermost
    /// `call_function_sync` in progress; 0 outside one.
    pub fn native_call_floor(&self) -> usize {
        self.native_call_floors.last().copied().unwrap_or(0)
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

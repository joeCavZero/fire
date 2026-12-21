use crate::core::*;

#[derive(Debug, Clone)]
pub struct FireFrame {
    pub program_counter: usize,
    pub base: usize,
    pub procedure: FireHeapPtr,
    pub params_count: usize,
    pub is_try: bool,
    pub reserved_locals: Vec<usize>,
    pub call_position: Option<FirePosition>,
}

impl FireFrame {
    pub fn new(procedure: FireHeapPtr, base: usize, params_count: usize) -> Self {
        FireFrame {
            program_counter: 0,
            base,
            procedure,
            params_count,
            is_try: false,
            reserved_locals: Vec::new(),
            call_position: None,
        }
    }
    pub fn new_positioned(
        procedure: FireHeapPtr,
        base: usize,
        params_count: usize,
        position: FirePosition,
    ) -> Self {
        FireFrame {
            program_counter: 0,
            base,
            procedure,
            params_count,
            is_try: false,
            reserved_locals: Vec::new(),
            call_position: Some(position),
        }
    }
    pub fn new_try(procedure: FireHeapPtr, base: usize, params_count: usize) -> Self {
        Self {
            program_counter: 0,
            base,
            procedure,
            params_count,
            is_try: true,
            reserved_locals: Vec::new(),
            call_position: None,
        }
    }

    pub fn new_try_positioned(
        procedure: FireHeapPtr,
        base: usize,
        params_count: usize,
        position: FirePosition,
    ) -> Self {
        Self {
            program_counter: 0,
            base,
            procedure,
            params_count,
            is_try: true,
            reserved_locals: Vec::new(),
            call_position: Some(position),
        }
    }

    pub fn new_positioned_optional(
        procedure: FireHeapPtr,
        base: usize,
        params_count: usize,
        call_position: Option<FirePosition>,
    ) -> Self {
        Self {
            procedure,
            base,
            params_count,
            program_counter: 0,
            is_try: false,
            reserved_locals: Vec::new(),
            call_position,
        }
    }

    pub fn new_try_positioned_optional(
        procedure: FireHeapPtr,
        base: usize,
        params_count: usize,
        position: Option<FirePosition>,
    ) -> Self {
        Self {
            procedure,
            base,
            params_count,
            program_counter: 0,
            is_try: true,
            reserved_locals: Vec::new(),
            call_position: position,
        }
    }

    pub fn equals(&self, rhs: &Self) -> bool {
        self.program_counter == rhs.program_counter
            && self.base == rhs.base
            && self.procedure == rhs.procedure
            && self.params_count == rhs.params_count
            && self.reserved_locals == rhs.reserved_locals
    }
}

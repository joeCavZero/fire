use std::collections::HashMap;
use std::collections::HashSet;
use std::time::Instant;

use crate::binary::*;
use crate::core::binding::*;
use crate::core::boxed::*;
use crate::core::cell::*;
use crate::core::colour::*;
use crate::core::error::*;
use crate::core::frame::*;
use crate::core::function::*;
use crate::core::garbage_collector::*;
use crate::core::position::*;
use crate::core::runtime::*;
use crate::core::thread::*;
use crate::core::unit::*;
use crate::core::utils::*;
use crate::core::value::*;
use crate::core::vector::*;
use crate::generator::*;
use crate::lexer::*;
use crate::optimizer::*;
use crate::parser::*;

pub struct FireEnv {
    heap: HashMap<FireHeapPtr, FireColouredValue>,
    name_pool: HashMap<FireNamePoolPtr, String>,
    active_threads: HashSet<FireHeapPtr>,
    pinned: HashSet<FireHeapPtr>,
    garbage_collector_interval: std::time::Duration,
    next_heap_ptr: usize,
    custom_access_cache: HashMap<FireNamePoolPtr, FireHeapPtr>,
}

impl FireEnv {
    pub fn new() -> Self {
        Self {
            heap: HashMap::new(),
            name_pool: HashMap::new(),
            pinned: HashSet::new(),
            garbage_collector_interval: std::time::Duration::from_secs(120),
            active_threads: HashSet::new(),
            next_heap_ptr: 0,
            custom_access_cache: HashMap::new(),
        }
    }

    pub fn set_garbage_collector_interval(&mut self, interval: std::time::Duration) {
        self.garbage_collector_interval = interval;
    }

    pub fn heap(&self) -> &HashMap<FireHeapPtr, FireColouredValue> {
        &self.heap
    }

    pub fn heap_mut(&mut self) -> &mut HashMap<FireHeapPtr, FireColouredValue> {
        &mut self.heap
    }

    pub fn pinned(&self) -> &HashSet<FireHeapPtr> {
        &self.pinned
    }

    pub fn pinned_mut(&mut self) -> &mut HashSet<FireHeapPtr> {
        &mut self.pinned
    }

    pub fn custom_access_cache(&self) -> &HashMap<FireNamePoolPtr, FireHeapPtr> {
        &self.custom_access_cache
    }

    pub fn custom_access_cache_mut(&mut self) -> &mut HashMap<FireNamePoolPtr, FireHeapPtr> {
        &mut self.custom_access_cache
    }

    pub fn active_threads(&self) -> &HashSet<FireHeapPtr> {
        &self.active_threads
    }

    pub fn active_threads_mut(&mut self) -> &mut HashSet<FireHeapPtr> {
        &mut self.active_threads
    }

    pub fn activate_thread(&mut self, thread: FireHeapPtr) {
        self.active_threads.insert(thread);
    }

    pub fn load_script_from_binary_value_using(
        &mut self,
        file: &FireBinaryFile,
        using_unit: &FireUnit,
    ) -> Result<FireUnit, FireError> {
        if file.entry_kind != FireBinaryEntryKind::Script {
            return Err(FireError::InvalidState(
                "expected a script in Fireuin binary file".to_string(),
            ));
        }
        fire_binary_to_unit(self, file, using_unit)
    }

    pub fn load_program_from_binary_value_using(
        &mut self,
        file: &FireBinaryFile,
        using_unit: &FireUnit,
    ) -> Result<FireUnit, FireError> {
        if file.entry_kind != FireBinaryEntryKind::Program {
            return Err(FireError::InvalidState(
                "expected a program in Fireuin binary file".to_string(),
            ));
        }
        fire_binary_to_unit(self, file, using_unit)
    }

    pub fn load_script_from_source(
        &mut self,
        position_id: usize,
        source: &str,
    ) -> Result<FireUnit, FireError> {
        let using_unit = FireUnit::library();

        self.load_script_from_source_using(source, &using_unit, position_id)
    }

    pub fn load_script_from_source_using(
        &mut self,
        source: &str,
        using_unit: &FireUnit,
        position_id: usize,
    ) -> Result<FireUnit, FireError> {
        let tokens = match lex_source(source.to_string(), position_id) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let ast = match parse_script(tokens) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let optast = match optimize_ast(ast, FireOptimizerConfig::aggressive()) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let unit = match generate_ast_using(self, &optast, using_unit) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        Ok(unit)
    }

    pub fn load_program_from_source(
        &mut self,
        source: &str,
        position_id: usize,
    ) -> Result<FireUnit, FireError> {
        let using_unit = FireUnit::library();

        self.load_program_from_source_using(source, &using_unit, position_id)
    }

    pub fn load_program_from_source_using(
        &mut self,
        source: &str,
        using_unit: &FireUnit,
        position_id: usize,
    ) -> Result<FireUnit, FireError> {
        let tokens = match lex_source(source.to_string(), position_id) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let ast = match parse_program(tokens) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let optast = match optimize_ast(ast, FireOptimizerConfig::aggressive()) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let unit = match generate_ast_using(self, &optast, using_unit) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        Ok(unit)
    }

    pub fn compile_program_to_binary(
        &mut self,
        source: &str,
        position_id: usize,
    ) -> Result<Vec<u8>, FireError> {
        let using_unit = FireUnit::library();

        self.compile_program_to_binary_using(
            source,
            &using_unit,
            &FireBinaryBuildOptions::default(),
            position_id,
        )
    }

    pub fn compile_program_to_binary_using(
        &mut self,
        source: &str,
        using_unit: &FireUnit,
        options: &FireBinaryBuildOptions,
        position_id: usize,
    ) -> Result<Vec<u8>, FireError> {
        let unit = match self.load_program_from_source_using(source, using_unit, position_id) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        let file = match fire_binary_from_unit_using(
            self,
            &unit,
            using_unit,
            FireBinaryEntryKind::Program,
            options,
        ) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        match fire_binary_encode(&file) {
            Ok(bytes) => Ok(bytes),
            Err(e) => Err(e),
        }
    }

    pub fn compile_script_to_binary(
        &mut self,
        source: &str,
        position_id: usize,
    ) -> Result<Vec<u8>, FireError> {
        let using_unit = FireUnit::library();

        self.compile_script_to_binary_using(
            source,
            &using_unit,
            &FireBinaryBuildOptions::default(),
            position_id,
        )
    }

    pub fn compile_script_to_binary_using(
        &mut self,
        source: &str,
        using_unit: &FireUnit,
        options: &FireBinaryBuildOptions,
        position_id: usize,
    ) -> Result<Vec<u8>, FireError> {
        let unit = match self.load_script_from_source_using(source, using_unit, position_id) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        let file = match fire_binary_from_unit_using(
            self,
            &unit,
            using_unit,
            FireBinaryEntryKind::Script,
            options,
        ) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        match fire_binary_encode(&file) {
            Ok(bytes) => Ok(bytes),
            Err(e) => Err(e),
        }
    }

    pub fn load_program_from_binary(&mut self, bytes: &[u8]) -> Result<FireUnit, FireError> {
        let using_unit = FireUnit::library();

        self.load_program_from_binary_using(bytes, &using_unit)
    }

    pub fn load_program_from_binary_using(
        &mut self,
        bytes: &[u8],
        using_unit: &FireUnit,
    ) -> Result<FireUnit, FireError> {
        let file = match fire_binary_decode(bytes) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        if file.entry_kind != FireBinaryEntryKind::Program {
            return Err(FireError::InvalidState(
                "expected a program in Fireuin binary file".to_string(),
            ));
        }

        match fire_binary_to_unit(self, &file, using_unit) {
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    pub fn load_script_from_binary(&mut self, bytes: &[u8]) -> Result<FireUnit, FireError> {
        let using_unit = FireUnit::library();

        self.load_script_from_binary_using(bytes, &using_unit)
    }

    pub fn load_script_from_binary_using(
        &mut self,
        bytes: &[u8],
        using_unit: &FireUnit,
    ) -> Result<FireUnit, FireError> {
        let file = match fire_binary_decode(bytes) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        if file.entry_kind != FireBinaryEntryKind::Script {
            return Err(FireError::InvalidState(
                "expected a script in Fireuin binary file".to_string(),
            ));
        }

        match fire_binary_to_unit(self, &file, using_unit) {
            Ok(v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    pub fn run(&mut self, init: FireHeapPtr, unit: &FireUnit) -> Result<FireBindedCell, FireError> {
        let main_thread = self.create_thread(init, 0, Vec::new(), FireThreadState::Running);

        self.run_scheduler(main_thread, unit)
    }

    pub fn run_global_function(
        &mut self,
        name: &str,
        unit: &FireUnit,
        args: Vec<FireBindedCell>,
    ) -> Result<FireBindedCell, FireError> {
        let name_ptr = self.ensure_pooled_name_ptr(name.to_string());

        let function_ptr = match unit.get_global(name_ptr) {
            Some(value) => *value.value(),
            None => return Err(FireError::NameNotFound(name_ptr)),
        };

        match self.get_heap(function_ptr) {
            Some(FireValue::Box(FireBox::Function(_))) => {}
            Some(_) => return Err(FireError::ExpectedFunction),
            None => return Err(FireError::HeapValueNotFound(function_ptr)),
        }

        let main_thread = self.create_thread(function_ptr, 0, args, FireThreadState::Running);

        self.run_scheduler(main_thread, unit)
    }

    pub fn run_scheduler(
        &mut self,
        main_thread: FireHeapPtr,
        unit: &FireUnit,
    ) -> Result<FireBindedCell, FireError> {
        let gc_interval = self.garbage_collector_interval;
        let mut last_gc = std::time::Instant::now();

        loop {
            if last_gc.elapsed() >= gc_interval {
                self.mark_and_sweep();
                last_gc = std::time::Instant::now();
            }

            let threads: Vec<FireHeapPtr> = self.active_threads.iter().cloned().collect();

            let mut any_running = false;

            for thread_ptr in threads {
                let state = match self.get_thread(thread_ptr) {
                    Ok(v) => v.state.clone(),

                    Err(FireError::ThreadNotFound(_)) => {
                        self.active_threads.remove(&thread_ptr);
                        continue;
                    }

                    Err(e) => return Err(e),
                };

                match state {
                    FireThreadState::Running => {
                        any_running = true;

                        match step_thread(self, thread_ptr, unit) {
                            Ok(Some(result)) => {
                                {
                                    let thread = match self.get_thread_mut(thread_ptr) {
                                        Ok(v) => v,
                                        Err(e) => return Err(e),
                                    };

                                    thread.result = FireThreadResult::Returned(result.clone());
                                    thread.state = FireThreadState::Finished;
                                }

                                self.active_threads.remove(&thread_ptr);

                                if thread_ptr == main_thread {
                                    return Ok(result);
                                }
                            }

                            Ok(None) => {
                                let should_yield = {
                                    let thread = match self.get_thread_mut(thread_ptr) {
                                        Ok(v) => v,
                                        Err(e) => return Err(e),
                                    };

                                    if thread.quantum == 0 {
                                        thread.quantum = 1;
                                        true
                                    } else {
                                        false
                                    }
                                };

                                if should_yield {
                                    continue;
                                }
                            }

                            Err(e) => {
                                {
                                    let thread = match self.get_thread_mut(thread_ptr) {
                                        Ok(v) => v,
                                        Err(e) => return Err(e),
                                    };

                                    thread.result = FireThreadResult::Failed(Box::new(e.clone()));
                                    thread.state = FireThreadState::Failed;
                                }

                                self.active_threads.remove(&thread_ptr);

                                if thread_ptr == main_thread {
                                    return Err(e);
                                }
                            }
                        }
                    }

                    FireThreadState::Finished
                    | FireThreadState::Failed
                    | FireThreadState::Cancelled => {
                        self.active_threads.remove(&thread_ptr);
                    }

                    FireThreadState::Sleeping(until) => {
                        any_running = true;

                        if Instant::now() >= until {
                            match self.get_thread_mut(thread_ptr) {
                                Ok(thread) => {
                                    thread.state = FireThreadState::Running;
                                }

                                Err(e) => {
                                    return Err(e);
                                }
                            }
                        }
                    }

                    FireThreadState::Waiting(waiting_for) => {
                        any_running = true;

                        match self.get_heap(waiting_for) {
                            Some(FireValue::Box(FireBox::Thread(target_thread))) => {
                                match target_thread.state {
                                    FireThreadState::Finished
                                    | FireThreadState::Failed
                                    | FireThreadState::Cancelled => {
                                        match self.get_thread_mut(thread_ptr) {
                                            Ok(thread) => {
                                                thread.state = FireThreadState::Running;
                                            }

                                            Err(e) => {
                                                return Err(e);
                                            }
                                        }
                                    }

                                    _ => {}
                                }
                            }

                            Some(_) => {
                                // O ponteiro existe, mas não aponta para uma thread.
                                // Isso significa que a thread atual está esperando um recurso
                                // genérico, como Mutex, Channel ou Once.
                                //
                                // O scheduler não deve acordar essa thread automaticamente.
                                // Ela só deve voltar para Running quando alguma native chamar:
                                //
                                // env.wake_thread(waiting_for)
                                // ou
                                // env.wake_threads(waiting_for)
                            }

                            None => match self.get_thread_mut(thread_ptr) {
                                Ok(thread) => {
                                    thread.state = FireThreadState::Running;
                                }

                                Err(e) => {
                                    return Err(e);
                                }
                            },
                        }
                    }

                    FireThreadState::Paused => {}
                }
            }

            if !any_running {
                return Err(FireError::InvalidState("no running threads".to_string()));
            }
        }
    }

    fn next_name_ptr(&self) -> FireNamePoolPtr {
        self.name_pool
            .keys()
            .max()
            .map(|v| *v + FireNamePoolPtr(1).into())
            .unwrap_or(FireNamePoolPtr(0))
    }

    fn next_heap_ptr(&mut self) -> FireHeapPtr {
        while self.heap.contains_key(&FireHeapPtr(self.next_heap_ptr)) {
            self.next_heap_ptr += 1;
        }

        let ptr = FireHeapPtr(self.next_heap_ptr);
        self.next_heap_ptr += 1;
        ptr
    }

    pub fn ensure_pooled_name_ptr(&mut self, name: String) -> FireNamePoolPtr {
        for (name_ptr, pooled_name) in &self.name_pool {
            if pooled_name == &name {
                return *name_ptr;
            }
        }

        let name_ptr = self.next_name_ptr();
        self.name_pool.insert(name_ptr, name);
        name_ptr
    }

    pub fn get_pooled_name(&self, name: FireNamePoolPtr) -> Option<&String> {
        self.name_pool.get(&name)
    }

    pub fn create_heap_value(&mut self, value: FireValue) -> FireHeapPtr {
        let value_ptr = self.next_heap_ptr();
        self.heap.insert(value_ptr, FireColoured::new(value));
        value_ptr
    }

    pub fn create_vector_from_cells(
        &mut self,
        cells: impl IntoIterator<Item = FireBindedCell>,
    ) -> Result<FireHeapPtr, FireError> {
        let mut vector = FireVector::new_empty();

        for cell in cells {
            vector.push(cell);
        }

        Ok(self.create_heap_value(FireValue::Box(FireBox::Vector(vector))))
    }

    pub fn get_coloured_heap(&self, value: FireHeapPtr) -> Option<&FireColouredValue> {
        self.heap.get(&value)
    }

    pub fn get_coloured_heap_mut(&mut self, value: FireHeapPtr) -> Option<&mut FireColouredValue> {
        self.heap.get_mut(&value)
    }

    pub fn get_heap(&self, value: FireHeapPtr) -> Option<&FireValue> {
        match self.heap.get(&value) {
            Some(v) => Some(&v.value),
            None => None,
        }
    }

    pub fn get_heap_mut(&mut self, value: FireHeapPtr) -> Option<&mut FireValue> {
        match self.heap.get_mut(&value) {
            Some(v) => Some(&mut v.value),
            None => None,
        }
    }

    pub fn assign_heap(&mut self, heap: FireHeapPtr, value: FireValue) -> Result<(), FireError> {
        match self.get_heap_mut(heap) {
            Some(heap_value) => {
                *heap_value = value;
                return Ok(());
            }
            None => {
                return Err(FireError::HeapValueNotFound(heap));
            }
        };
    }

    pub fn create_thread(
        &mut self,
        procedure: FireHeapPtr,
        base: usize,
        params: Vec<FireBindedCell>,
        state: FireThreadState,
    ) -> FireHeapPtr {
        let t = FireValue::Box(FireBox::Thread(FireThread::new(
            procedure, base, params, state,
        )));
        let tptr = self.create_heap_value(t);
        self.active_threads.insert(tptr);
        tptr
    }

    pub fn push_thread_binded_stated_cell(
        &mut self,
        thread: FireHeapPtr,
        cell: FireBindedCell,
    ) -> Result<(), FireError> {
        match self.get_thread_mut(thread) {
            Ok(thread) => {
                thread.stack.push(cell);
                Ok(())
            }
            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    pub fn get_thread_latest_binded_stated_cell(
        &self,
        thread: FireHeapPtr,
        offset: usize,
    ) -> Result<&FireBindedCell, FireError> {
        match self.get_thread(thread) {
            Ok(thread) => {
                if thread.stack.len() <= offset {
                    return Err(FireError::StackUnderflow);
                }

                let index = thread.stack.len() - offset - 1;

                match thread.stack.get(index) {
                    Some(v) => Ok(v),
                    None => Err(FireError::StackUnderflow),
                }
            }

            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    pub fn get_thread_2_latests_binded_stated_cell_cloned(
        &self,
        thread: FireHeapPtr,
    ) -> Result<(FireBindedCell, FireBindedCell), FireError> {
        match self.get_heap(thread) {
            Some(h) => {
                if let FireValue::Box(FireBox::Thread(thread)) = h {
                    if thread.stack.len() < 2 {
                        return Err(FireError::StackUnderflow);
                    }

                    let rhs_index = thread.stack.len() - 1;
                    let lhs_index = thread.stack.len() - 2;

                    match (thread.stack.get(lhs_index), thread.stack.get(rhs_index)) {
                        (Some(lhs), Some(rhs)) => Ok((lhs.clone(), rhs.clone())),

                        _ => Err(FireError::StackUnderflow),
                    }
                } else {
                    Err(FireError::ExpectedThread)
                }
            }
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn get_thread_latest_n_binded_stated_cells_cloned(
        &self,
        thread: FireHeapPtr,
        n: usize,
    ) -> Result<Vec<FireBindedCell>, FireError> {
        match self.get_thread(thread) {
            Ok(thread) => {
                if thread.stack.len() < n {
                    return Err(FireError::StackUnderflow);
                }

                Ok(thread.stack[thread.stack.len() - n..].to_vec())
            }

            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    pub fn pop_thread_stack_n_times(
        &mut self,
        thread: FireHeapPtr,
        n: usize,
    ) -> Result<(), FireError> {
        match self.get_thread_mut(thread) {
            Ok(thread) => {
                for _ in 0..n {
                    match thread.stack.pop() {
                        Some(_) => {}
                        None => return Err(FireError::StackUnderflow),
                    }
                }

                Ok(())
            }

            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    pub fn get_thread_local(
        &self,
        thread: FireHeapPtr,
        local: usize,
    ) -> Result<&FireBindedCell, FireError> {
        match self.get_heap(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                let base = match thread.frames.last() {
                    Some(frame) => frame.base,
                    None => return Err(FireError::FrameNotFound),
                };

                match base.checked_add(local) {
                    Some(index) => match thread.stack.get(index) {
                        Some(cell) => Ok(cell),
                        None => Err(FireError::LocalNotFound(local)),
                    },

                    None => Err(FireError::InvalidFrame),
                }
            }
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn set_thread_local(
        &mut self,
        thread: FireHeapPtr,
        local: usize,
        value: FireBindedCell,
    ) -> Result<(), FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                let base = match thread.frames.last() {
                    Some(frame) => frame.base,
                    None => return Err(FireError::FrameNotFound),
                };

                match base.checked_add(local) {
                    Some(index) => match thread.stack.get_mut(index) {
                        Some(cell) => match cell {
                            FireBinded::Mutable(_) => {
                                *cell = value;
                                Ok(())
                            }

                            FireBinded::Immutable(_) => {
                                *cell = value;
                                Ok(())
                            }
                        },
                        None => Err(FireError::LocalNotFound(local)),
                    },

                    None => Err(FireError::InvalidFrame),
                }
            }

            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn reserve_thread_local(
        &mut self,
        thread: FireHeapPtr,
        local: usize,
    ) -> Result<(), FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                let frame = match thread.frames.last_mut() {
                    Some(frame) => frame,
                    None => return Err(FireError::FrameNotFound),
                };

                if frame.reserved_locals.contains(&local) {
                    return Ok(());
                }

                let index = match frame.base.checked_add(local) {
                    Some(index) => index,
                    None => return Err(FireError::InvalidFrame),
                };

                if index > thread.stack.len() {
                    return Err(FireError::LocalNotFound(local));
                }

                thread
                    .stack
                    .insert(index, FireBinded::Mutable(FireCell::Nil));
                frame.reserved_locals.push(local);

                Ok(())
            }

            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn set_thread_program_counter(
        &mut self,
        thread: FireHeapPtr,
        target: usize,
    ) -> Result<(), FireError> {
        match self.get_thread_mut(thread) {
            Ok(thread) => match thread.frames.last_mut() {
                Some(frame) => {
                    frame.program_counter = target;
                    Ok(())
                }
                None => Err(FireError::FrameNotFound),
            },
            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    pub fn push_thread_frame(
        &mut self,
        thread: FireHeapPtr,
        frame: FireFrame,
    ) -> Result<(), FireError> {
        match self.get_thread_mut(thread) {
            Ok(thread) => {
                thread.frames.push(frame);
                Ok(())
            }

            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    pub fn pop_thread_stack_at(
        &mut self,
        thread: FireHeapPtr,
        offset: usize,
    ) -> Result<FireBindedCell, FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                if thread.stack.len() <= offset {
                    return Err(FireError::StackUnderflow);
                }

                let index = thread.stack.len() - offset - 1;

                Ok(thread.stack.remove(index))
            }
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn get_thread_stack_len(&self, thread: FireHeapPtr) -> Result<usize, FireError> {
        match self.get_thread(thread) {
            Ok(thread) => Ok(thread.stack.len()),
            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    fn push_call_frame(
        &mut self,
        thread: FireHeapPtr,
        function_ptr: FireHeapPtr,
        base: usize,
        params_count: usize,
        is_try: bool,
        position: Option<FirePosition>,
    ) -> Result<(), FireError> {
        let frame = if is_try {
            FireFrame::new_try_positioned_optional(function_ptr, base, params_count, position)
        } else {
            FireFrame::new_positioned_optional(function_ptr, base, params_count, position)
        };

        self.push_thread_frame(thread, frame)
    }

    pub fn execute_function_call(
        &mut self,
        thread: FireHeapPtr,
        args_count: usize,
        is_try: bool,
        position: Option<FirePosition>,
    ) -> Result<(), FireError> {
        let stack_len = match self.get_thread_stack_len(thread) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };

        // Isso não é "argumento faltando" da linguagem.
        // Isso é stack malformada: nem existe callee suficiente na stack.
        if stack_len < args_count + 1 {
            return Err(FireError::StackUnderflow);
        }

        let function_index = stack_len - args_count - 1;

        let function_ptr = {
            let function_cell = match self.get_thread_latest_binded_stated_cell(thread, args_count)
            {
                Ok(v) => v,
                Err(e) => return Err(e),
            };

            match function_cell.value() {
                FireCell::Reference(ptr) => *ptr,
                _ => return Err(FireError::ExpectedReference),
            }
        };

        let function = match self.get_heap(function_ptr) {
            Some(FireValue::Box(FireBox::Function(function))) => function.clone(),
            Some(_) => return Err(FireError::ExpectedFunction),
            None => return Err(FireError::HeapValueNotFound(function_ptr)),
        };

        match function {
            FireFunction::Native(_) => {
                // Native ainda não tem metadado de quantidade esperada.
                // Então mantém comportamento dinâmico: passa tudo que foi enviado.
                match self.pop_thread_stack_at(thread, args_count) {
                    Ok(_) => {}
                    Err(e) => return Err(e),
                };

                match self.push_call_frame(
                    thread,
                    function_ptr,
                    function_index,
                    args_count,
                    is_try,
                    position.clone(),
                ) {
                    Ok(()) => {}
                    Err(e) => return Err(e),
                };

                Ok(())
            }

            FireFunction::Bytecode(func_btc) => {
                let args =
                    match self.get_thread_latest_n_binded_stated_cells_cloned(thread, args_count) {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    };

                match self.pop_thread_stack_n_times(thread, args_count + 1) {
                    Ok(()) => {}
                    Err(e) => return Err(e),
                };

                match func_btc.params {
                    FireBytecodeFunctionParams::Fixed(expected_count) => {
                        // Usa só os argumentos necessários.
                        // Se faltar, completa com nil.
                        for i in 0..expected_count {
                            let arg = match args.get(i) {
                                Some(arg) => arg.clone(),
                                None => FireBinded::Mutable(FireCell::Nil),
                            };

                            match self.push_thread_binded_stated_cell(thread, arg) {
                                Ok(()) => {}
                                Err(e) => return Err(e),
                            };
                        }

                        match self.push_call_frame(
                            thread,
                            function_ptr,
                            function_index,
                            expected_count,
                            is_try,
                            position.clone(),
                        ) {
                            Ok(()) => {}
                            Err(e) => return Err(e),
                        };

                        Ok(())
                    }

                    FireBytecodeFunctionParams::Variadic(fixed_count) => {
                        // Primeiro empilha os argumentos fixos.
                        // Se faltar algum fixo, completa com nil.
                        for i in 0..fixed_count {
                            let arg = match args.get(i) {
                                Some(arg) => arg.clone(),
                                None => FireBinded::Mutable(FireCell::Nil),
                            };

                            match self.push_thread_binded_stated_cell(thread, arg) {
                                Ok(()) => {}
                                Err(e) => return Err(e),
                            };
                        }

                        // O resto vira vetor.
                        // Se não tiver resto, vira [].
                        let rest = if args.len() > fixed_count {
                            args[fixed_count..].to_vec()
                        } else {
                            Vec::new()
                        };

                        let vector_ptr = self.create_heap_value(FireValue::Box(FireBox::Vector(
                            FireVector::new(rest),
                        )));

                        match self.push_thread_binded_stated_cell(
                            thread,
                            FireBinded::Mutable(FireCell::Reference(vector_ptr)),
                        ) {
                            Ok(()) => {}
                            Err(e) => return Err(e),
                        };

                        match self.push_call_frame(
                            thread,
                            function_ptr,
                            function_index,
                            fixed_count + 1,
                            is_try,
                            position.clone(),
                        ) {
                            Ok(()) => {}
                            Err(e) => return Err(e),
                        };

                        Ok(())
                    }
                }
            }
        }
    }

    pub fn get_thread_latest_frame(&self, thread: FireHeapPtr) -> Result<&FireFrame, FireError> {
        match self.get_heap(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => match thread.frames.last() {
                Some(frame) => Ok(frame),
                None => Err(FireError::FrameNotFound),
            },
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn pop_thread_frame(&mut self, thread: FireHeapPtr) -> Result<FireFrame, FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => match thread.frames.pop() {
                Some(frame) => Ok(frame),
                None => Err(FireError::FrameNotFound),
            },
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn truncate_thread_stack(
        &mut self,
        thread: FireHeapPtr,
        len: usize,
    ) -> Result<(), FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.stack.truncate(len);
                Ok(())
            }
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn get_thread_frames_len(&self, thread: FireHeapPtr) -> Result<usize, FireError> {
        match self.get_heap(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => Ok(thread.frames.len()),
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn recover_thread_try_error(&mut self, thread: FireHeapPtr) -> Result<bool, FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                let mut try_frame = None;

                while let Some(frame) = thread.frames.pop() {
                    if frame.is_try {
                        try_frame = Some(frame);
                        break;
                    }
                }

                match try_frame {
                    Some(frame) => {
                        thread.stack.truncate(frame.base);

                        thread.stack.push(FireBinded::Mutable(FireCell::Nil));

                        thread
                            .stack
                            .push(FireBinded::Mutable(FireCell::Bool(false)));

                        Ok(true)
                    }

                    None => Ok(false),
                }
            }
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    fn get_thread(&self, thread: FireHeapPtr) -> Result<&FireThread, FireError> {
        match self.get_heap(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => Ok(thread),
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    fn get_thread_mut(&mut self, thread: FireHeapPtr) -> Result<&mut FireThread, FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => Ok(thread),
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn get_value_from_cell(&self, cell: FireCell) -> Result<FireValue, FireError> {
        match cell {
            FireCell::Reference(ptr) => match self.get_heap(ptr) {
                Some(value) => Ok(value.clone()),
                None => Err(FireError::HeapValueNotFound(ptr)),
            },

            _ => Ok(FireValue::Cell(cell)),
        }
    }

    pub fn get_box_from_cell(&self, cell: FireCell) -> Result<FireBox, FireError> {
        match cell {
            FireCell::Reference(ptr) => match self.get_heap(ptr) {
                Some(FireValue::Box(value)) => Ok(value.clone()),
                _ => Err(FireError::HeapValueNotFound(ptr)),
            },

            _ => Err(FireError::ExpectedReference),
        }
    }

    pub fn get_cell_from_value(&mut self, value: FireValue) -> Result<FireCell, FireError> {
        match value {
            FireValue::Cell(cell) => Ok(cell),
            FireValue::Box(value) => {
                let ptr = self.create_heap_value(FireValue::Box(value));
                Ok(FireCell::Reference(ptr))
            }
        }
    }

    pub fn set_thread_state(
        &mut self,
        thread: FireHeapPtr,
        state: FireThreadState,
    ) -> Result<(), FireError> {
        match self.get_thread_mut(thread) {
            Ok(thread) => {
                thread.state = state;
                Ok(())
            }
            Err(e) => Err(e.push(FireError::ThreadNotFound(thread))),
        }
    }

    pub fn wake_thread(&mut self, resource: FireHeapPtr) -> Result<bool, FireError> {
        let threads: Vec<FireHeapPtr> = self.active_threads.iter().cloned().collect();

        for thread_ptr in threads {
            let should_wake = match self.get_thread(thread_ptr) {
                Ok(thread) => match thread.state {
                    FireThreadState::Waiting(waiting_for) => waiting_for == resource,
                    _ => false,
                },

                Err(FireError::ThreadNotFound(_)) => {
                    self.active_threads.remove(&thread_ptr);
                    false
                }

                Err(e) => {
                    return Err(e);
                }
            };

            if should_wake {
                match self.get_thread_mut(thread_ptr) {
                    Ok(thread) => {
                        thread.state = FireThreadState::Running;
                        return Ok(true);
                    }

                    Err(e) => {
                        return Err(e);
                    }
                }
            }
        }

        Ok(false)
    }

    pub fn wake_threads(&mut self, resource: FireHeapPtr) -> Result<usize, FireError> {
        let mut count = 0usize;
        let threads: Vec<FireHeapPtr> = self.active_threads.iter().cloned().collect();

        for thread_ptr in threads {
            let should_wake = match self.get_thread(thread_ptr) {
                Ok(thread) => match thread.state {
                    FireThreadState::Waiting(waiting_for) => waiting_for == resource,
                    _ => false,
                },

                Err(FireError::ThreadNotFound(_)) => {
                    self.active_threads.remove(&thread_ptr);
                    false
                }

                Err(e) => {
                    return Err(e);
                }
            };

            if should_wake {
                match self.get_thread_mut(thread_ptr) {
                    Ok(thread) => {
                        thread.state = FireThreadState::Running;
                        count += 1;
                    }

                    Err(e) => {
                        return Err(e);
                    }
                }
            }
        }

        Ok(count)
    }

    pub fn run_isolated(
        &mut self,
        function: FireHeapPtr,
        unit: &FireUnit,
    ) -> Result<FireBindedCell, FireError> {
        match self.run_isolated_with_args(function, unit, Vec::new()) {
            Ok(result) => Ok(result),
            Err(e) => Err(e),
        }
    }

    pub fn run_isolated_with_args(
        &mut self,
        function: FireHeapPtr,
        unit: &FireUnit,
        args: Vec<FireBindedCell>,
    ) -> Result<FireBindedCell, FireError> {
        let old_active_threads = self.active_threads.clone();
        let mut added_pins = Vec::new();

        for thread in old_active_threads.iter() {
            if !self.pinned.contains(thread) {
                self.pinned.insert(*thread);
                added_pins.push(*thread);
            }
        }

        self.active_threads.clear();

        let main_thread = self.create_thread(function, 0, args, FireThreadState::Running);

        let result = self.run_scheduler(main_thread, unit);

        self.active_threads = old_active_threads;

        for ptr in added_pins {
            self.pinned.remove(&ptr);
        }

        result
    }

    pub fn load_function_from_source(
        &mut self,
        source: &str,
        position_id: usize,
    ) -> Result<(FireHeapPtr, FireUnit), FireError> {
        let using_unit = FireUnit::library();

        self.load_function_from_source_using(source, &using_unit, position_id)
    }

    pub fn load_function_from_source_using(
        &mut self,
        source: &str,
        using_unit: &FireUnit,
        position_id: usize,
    ) -> Result<(FireHeapPtr, FireUnit), FireError> {
        let unit = match self.load_script_from_source_using(source, using_unit, position_id) {
            Ok(unit) => unit,
            Err(e) => return Err(e),
        };

        let init = match unit.init() {
            Some(init) => init,
            None => {
                return Err(FireError::InvalidState(
                    "source did not generate init function".to_string(),
                ));
            }
        };

        let result = match self.run_isolated(init, &unit) {
            Ok(result) => result,
            Err(e) => return Err(e),
        };

        let function_ptr = match result.value() {
            FireCell::Reference(ptr) => *ptr,
            _ => return Err(FireError::ExpectedFunction),
        };

        match self.get_heap(function_ptr) {
            Some(FireValue::Box(FireBox::Function(_))) => Ok((function_ptr, unit)),
            Some(_) => Err(FireError::ExpectedFunction),
            None => Err(FireError::HeapValueNotFound(function_ptr)),
        }
    }

    pub fn run_function_from_source(
        &mut self,
        source: &str,
        args: Vec<FireBindedCell>,
        position_id: usize,
    ) -> Result<FireBindedCell, FireError> {
        let using_unit = FireUnit::library();

        self.run_function_from_source_using(source, &using_unit, args, position_id)
    }

    pub fn run_function_from_source_using(
        &mut self,
        source: &str,
        using_unit: &FireUnit,
        args: Vec<FireBindedCell>,
        position_id: usize,
    ) -> Result<FireBindedCell, FireError> {
        let (function_ptr, unit) =
            match self.load_function_from_source_using(source, using_unit, position_id) {
                Ok(result) => result,
                Err(e) => return Err(e),
            };

        match self.run_isolated_with_args(function_ptr, &unit, args) {
            Ok(result) => Ok(result),
            Err(e) => Err(e),
        }
    }
}

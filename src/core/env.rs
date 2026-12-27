use std::collections::HashMap;
use std::collections::HashSet;

use crate::core::binding::*;
use crate::core::boxed::*;
use crate::core::cell::*;
use crate::core::clock::*;
use crate::core::colour::*;
use crate::core::error::*;
use crate::core::frame::*;
use crate::core::function::*;
use crate::core::garbage_collector::*;
use crate::core::heap::*;
use crate::core::operation::*;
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

const DEFAULT_COLLECTOR_VALUES: usize = 100_000;
const DEFAULT_COLLECTOR_BYTES: usize = 32 * 1024 * 1024;
const DEFAULT_MAX_FRAMES: usize = 10_000;

/// How many callers an error that leaves a thread names, innermost first.
const MAX_CALL_POSITIONS: usize = 50;

/// How many instructions of a thread the scheduler runs before it goes to the
/// next one.
const STEPS_PER_TURN: usize = 64;

pub struct FireEnv {
    heap: FireHeap,
    /// The names, at the index their pointers hold.
    name_pool: Vec<String>,
    name_ptrs: HashMap<String, FireNamePoolPtr>,
    active_threads: HashSet<FireHeapPtr>,
    pinned: HashSet<FireHeapPtr>,
    garbage_collector_interval: std::time::Duration,
    garbage_collector_min_values: usize,
    garbage_collector_min_bytes: usize,
    /// Values, and their estimated bytes, created since the last collection.
    created_values: usize,
    created_bytes: usize,
    /// What the last collection left.
    surviving_values: usize,
    surviving_bytes: usize,
    max_frames: usize,
    max_steps: Option<u64>,
    /// How many more instructions the run in progress can execute.
    steps_left: u64,
    /// The first error of the run in progress for passing `max_steps`.
    step_limit_error: Option<FireError>,
    /// The runs in progress, one inside the other: the outermost comes from
    /// the host, the others from native functions.
    run_depth: usize,
    custom_access_cache: HashMap<FireNamePoolPtr, FireHeapPtr>,
    map_methods: HashMap<&'static str, FireHeapPtr>,
    /// Program-mode `var` / `const` globals whose initializer has not run yet,
    /// with their names: reading one is an error instead of a silent nil.
    uninitialized_globals: HashMap<FireHeapPtr, String>,
}

impl FireEnv {
    pub fn new() -> Self {
        Self {
            heap: FireHeap::new(),
            name_pool: Vec::new(),
            name_ptrs: HashMap::new(),
            pinned: HashSet::new(),
            garbage_collector_interval: std::time::Duration::from_secs(120),
            garbage_collector_min_values: DEFAULT_COLLECTOR_VALUES,
            garbage_collector_min_bytes: DEFAULT_COLLECTOR_BYTES,
            created_values: 0,
            created_bytes: 0,
            surviving_values: 0,
            surviving_bytes: 0,
            max_frames: DEFAULT_MAX_FRAMES,
            max_steps: None,
            steps_left: u64::MAX,
            step_limit_error: None,
            run_depth: 0,
            active_threads: HashSet::new(),
            custom_access_cache: HashMap::new(),
            map_methods: HashMap::new(),
            uninitialized_globals: HashMap::new(),
        }
    }

    /// Marks the global at `ptr` (named `name`) as not initialized yet.
    pub fn mark_uninitialized_global(&mut self, ptr: FireHeapPtr, name: String) {
        self.uninitialized_globals.insert(ptr, name);
    }

    /// The name of the global at `ptr` if it has not been initialized yet.
    pub fn uninitialized_global_name(&self, ptr: FireHeapPtr) -> Option<&String> {
        if self.uninitialized_globals.is_empty() {
            return None;
        }

        self.uninitialized_globals.get(&ptr)
    }

    /// Records that the value at `ptr` has been stored.
    pub fn mark_initialized(&mut self, ptr: FireHeapPtr) {
        if !self.uninitialized_globals.is_empty() {
            self.uninitialized_globals.remove(&ptr);
        }
    }

    /// The scheduler collects when this much time has passed since it last did
    /// (120 seconds by default; zero collects on every turn), or earlier, see
    /// `set_garbage_collector_min_values` and `set_garbage_collector_min_bytes`.
    pub fn set_garbage_collector_interval(&mut self, interval: std::time::Duration) {
        self.garbage_collector_interval = interval;
    }

    /// The scheduler collects when the values created since the last
    /// collection reach this number (100 thousand by default) and the number
    /// of values that collection left.
    pub fn set_garbage_collector_min_values(&mut self, values: usize) {
        self.garbage_collector_min_values = values;
    }

    /// The scheduler collects when the bytes created since the last collection
    /// reach this number (32 MB by default) and the bytes that collection left.
    /// Sizes are estimated when a value is created; what it grows afterwards
    /// only counts once a collection finds it alive.
    pub fn set_garbage_collector_min_bytes(&mut self, bytes: usize) {
        self.garbage_collector_min_bytes = bytes;
    }

    fn created_enough_to_collect(&self) -> bool {
        self.created_values >= self.garbage_collector_min_values.max(self.surviving_values)
            || self.created_bytes >= self.garbage_collector_min_bytes.max(self.surviving_bytes)
    }

    /// Called at the end of every collection with what it left.
    pub(crate) fn record_collection(&mut self, values: usize, bytes: usize) {
        self.created_values = 0;
        self.created_bytes = 0;
        self.surviving_values = values;
        self.surviving_bytes = bytes;
    }

    /// The most calls that can be in progress on one thread (10 thousand by
    /// default). One more fails with `FireError::StackOverflow`.
    pub fn set_max_frames(&mut self, frames: usize) {
        self.max_frames = frames;
    }

    /// The most instructions a run can execute; `None`, the default, is no
    /// limit. One more ends the run with `FireError::StepLimit`, which no `try`
    /// handles, and with it every active thread.
    ///
    /// All the threads of the run count together, with what native functions
    /// run inside it (`call_function_sync`, `run_isolated`). The limit is read
    /// when a run starts. It does not interrupt a native function.
    pub fn set_max_steps(&mut self, steps: Option<u64>) {
        self.max_steps = steps;
    }

    /// Counts one instruction. False if the run cannot execute it.
    pub(crate) fn take_step(&mut self) -> bool {
        match self.steps_left.checked_sub(1) {
            Some(left) => {
                self.steps_left = left;
                true
            }
            None => false,
        }
    }

    /// The error for an instruction that `take_step` refused.
    pub(crate) fn step_limit(&mut self, position: Option<FirePosition>) -> FireError {
        let error = match position {
            Some(position) => FireError::new_positioned_error(FireError::StepLimit, position),
            None => FireError::StepLimit,
        };

        self.step_limit_error.get_or_insert(error).clone()
    }

    /// Does `work`, which executes Fire code, as a run or, inside one, as part
    /// of it: only the outermost starts the count of `max_steps` again.
    pub(crate) fn in_run<T>(
        &mut self,
        work: impl FnOnce(&mut Self) -> Result<T, FireError>,
    ) -> Result<T, FireError> {
        /// Ends the run, also when a native function panics.
        struct Run<'a>(&'a mut FireEnv);

        impl Drop for Run<'_> {
            fn drop(&mut self) {
                self.0.run_depth -= 1;
            }
        }

        if self.run_depth == 0 {
            self.steps_left = self.max_steps.unwrap_or(u64::MAX);
            self.step_limit_error = None;
        }

        self.run_depth += 1;
        let run = Run(self);
        let result = work(&mut *run.0);
        drop(run);

        if self.run_depth > 0 {
            return result;
        }

        // A native function may have hidden the error of what it ran.
        match (self.step_limit_error.take(), result) {
            (Some(_), Err(e)) if e.is_step_limit() => Err(e),
            (Some(limit), _) => Err(limit),
            (None, result) => result,
        }
    }

    /// Collects now, for a host that knows a good moment, such as between two
    /// frames. What only the host refers to must be pinned.
    ///
    /// Fails inside a native function: the values that it, or the instruction
    /// that called it, is using may not be referred to by anything yet.
    pub fn collect_garbage(&mut self) -> Result<(), FireError> {
        if self.run_depth > 0 {
            return Err(FireError::InvalidState(
                "cannot collect garbage inside a native function: it may be using values that nothing refers to yet"
                    .to_string(),
            ));
        }

        self.mark_and_sweep();

        Ok(())
    }

    pub fn heap(&self) -> &FireHeap {
        &self.heap
    }

    pub fn heap_mut(&mut self) -> &mut FireHeap {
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

    /// Native map methods (`has`, `remove`, `len`, `keys`), created once and
    /// pinned so the collector never frees them.
    pub fn map_methods(&self) -> &HashMap<&'static str, FireHeapPtr> {
        &self.map_methods
    }

    pub fn map_methods_mut(&mut self) -> &mut HashMap<&'static str, FireHeapPtr> {
        &mut self.map_methods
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

        // The host reaches these through the unit, by name and at any time, so
        // they must outlive the runs in which no thread refers to them.
        self.pinned.extend(unit.init());
        self.pinned
            .extend(unit.globals().values().map(|global| *global.value()));

        Ok(unit)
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

        let global = match unit.get_global(name_ptr) {
            Some(value) => FireCell::Reference(*value.value()),
            None => return Err(FireError::NameNotFound(name_ptr)),
        };

        let function_ptr = match self.resolve_cell(&global) {
            FireCell::Reference(ptr) => ptr,
            _ => return Err(FireError::ExpectedFunction),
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
        self.in_run(|env| {
            let result = env.schedule(main_thread, unit);

            if let Some(limit) = env.step_limit_error.clone() {
                env.fail_active_threads(limit);
            }

            result
        })
    }

    /// Ends every active thread with `error`, so that none of them goes on in
    /// the next run.
    fn fail_active_threads(&mut self, error: FireError) {
        for thread_ptr in std::mem::take(&mut self.active_threads) {
            match self.get_thread_mut(thread_ptr) {
                Ok(thread)
                    if !matches!(
                        thread.state,
                        FireThreadState::Finished
                            | FireThreadState::Failed
                            | FireThreadState::Cancelled
                    ) =>
                {
                    thread.fail(error.clone());
                }
                _ => {}
            }
        }
    }

    fn schedule(
        &mut self,
        main_thread: FireHeapPtr,
        unit: &FireUnit,
    ) -> Result<FireBindedCell, FireError> {
        let gc_interval = self.garbage_collector_interval;
        let mut last_gc = FireInstant::now();

        // An interval of zero promises a collection between any two
        // instructions.
        let steps_per_turn = if gc_interval.is_zero() {
            1
        } else {
            STEPS_PER_TURN
        };

        let mut threads: Vec<FireHeapPtr> = Vec::new();

        loop {
            if self.created_enough_to_collect() || last_gc.elapsed() >= gc_interval {
                self.mark_and_sweep();
                last_gc = FireInstant::now();
            }

            threads.clear();
            threads.extend(&self.active_threads);

            // Whether something happened, or will with time, in this pass.
            let mut any_running = false;

            let mut waiting_for_thread = false;
            let mut waiting_for_resource = false;

            for thread_ptr in threads.iter().copied() {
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

                        for _ in 0..steps_per_turn {
                            match step(self, thread_ptr, unit) {
                                Ok(Some(result)) => {
                                    let thread = self.get_thread_mut(thread_ptr)?;
                                    thread.result = FireThreadResult::Returned(result.clone());
                                    thread.state = FireThreadState::Finished;

                                    self.active_threads.remove(&thread_ptr);

                                    if thread_ptr == main_thread {
                                        return Ok(result);
                                    }

                                    break;
                                }

                                Ok(None) => {
                                    let thread = self.get_thread_mut(thread_ptr)?;

                                    let yielded = thread.quantum == 0;
                                    if yielded {
                                        thread.quantum = 1;
                                    }

                                    let is_running =
                                        matches!(thread.state, FireThreadState::Running);

                                    if yielded || !is_running || self.created_enough_to_collect() {
                                        break;
                                    }
                                }

                                Err(e) => {
                                    let e = self.with_call_positions(thread_ptr, e);

                                    self.get_thread_mut(thread_ptr)?.fail(e.clone());
                                    self.active_threads.remove(&thread_ptr);

                                    // The limit of steps is of the whole run.
                                    if thread_ptr == main_thread || self.step_limit_error.is_some()
                                    {
                                        return Err(e);
                                    }

                                    break;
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

                        if FireInstant::now() >= until {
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
                        let is_over = match self.get_heap(waiting_for) {
                            Some(FireValue::Box(FireBox::Thread(target_thread))) => {
                                let is_done = matches!(
                                    target_thread.state,
                                    FireThreadState::Finished
                                        | FireThreadState::Failed
                                        | FireThreadState::Cancelled
                                );

                                waiting_for_thread |= !is_done;

                                is_done
                            }

                            // Any other value is a resource of the host, such as
                            // a channel. Only the host knows when it is ready: it
                            // calls `wake_thread` or `wake_threads`.
                            Some(_) => {
                                waiting_for_resource = true;

                                false
                            }

                            None => true,
                        };

                        if is_over {
                            any_running = true;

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

                    FireThreadState::Paused => {}
                }
            }

            if any_running {
                continue;
            }

            // Only running code wakes a thread that waits for a resource, and
            // no code will run again.
            if waiting_for_resource {
                return Err(FireError::InvalidState(
                    "deadlock: every thread is waiting and none can wake the others".to_string(),
                ));
            }

            if !waiting_for_thread {
                return Err(FireError::InvalidState("no running threads".to_string()));
            }
        }
    }

    pub fn ensure_pooled_name_ptr(&mut self, name: String) -> FireNamePoolPtr {
        if let Some(name_ptr) = self.name_ptrs.get(&name) {
            return *name_ptr;
        }

        let name_ptr = FireNamePoolPtr(self.name_pool.len());
        self.name_pool.push(name.clone());
        self.name_ptrs.insert(name, name_ptr);
        name_ptr
    }

    pub fn get_pooled_name(&self, name: FireNamePoolPtr) -> Option<&String> {
        self.name_pool.get(name.0)
    }

    pub fn create_heap_value(&mut self, value: FireValue) -> FireHeapPtr {
        self.created_values = self.created_values.saturating_add(1);
        self.created_bytes = self.created_bytes.saturating_add(estimated_size(&value));

        self.heap.insert(FireColoured::new(value))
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
        self.heap.get(value)
    }

    pub fn get_coloured_heap_mut(&mut self, value: FireHeapPtr) -> Option<&mut FireColouredValue> {
        self.heap.get_mut(value)
    }

    pub fn get_heap(&self, value: FireHeapPtr) -> Option<&FireValue> {
        match self.heap.get(value) {
            Some(v) => Some(&v.value),
            None => None,
        }
    }

    /// Direct access to the value at `value`. It does **not** check whether the
    /// value is frozen: use `modify_heap` to change vectors, maps and objects.
    pub fn get_heap_mut(&mut self, value: FireHeapPtr) -> Option<&mut FireValue> {
        match self.heap.get_mut(value) {
            Some(v) => Some(&mut v.value),
            None => None,
        }
    }

    /// The value a cell stands for: a reference to a heap value that is itself
    /// a cell (the storage of a global, or a member that shares it) is replaced
    /// by that cell.
    pub fn resolve_cell(&self, cell: &FireCell) -> FireCell {
        let mut cell = cell;

        while let FireCell::Reference(ptr) = cell {
            match self.get_heap(*ptr) {
                Some(FireValue::Cell(next)) => cell = next,
                _ => break,
            }
        }

        cell.clone()
    }

    /// The value at `ptr`, to change it: like `get_heap_mut`, but a frozen
    /// value or a string is refused with `FireError::FrozenValue`. This is what a native
    /// function should use.
    pub fn modify_heap(&mut self, ptr: FireHeapPtr) -> Result<&mut FireValue, FireError> {
        let ptr = self.check_can_modify(ptr)?;

        self.get_heap_mut(ptr)
            .ok_or(FireError::HeapValueNotFound(ptr))
    }

    /// Fails like `modify_heap` when the value at `ptr` can no longer change;
    /// otherwise gives the pointer of the value itself.
    pub(crate) fn check_can_modify(&self, ptr: FireHeapPtr) -> Result<FireHeapPtr, FireError> {
        let ptr = match self.resolve_cell(&FireCell::Reference(ptr)) {
            FireCell::Reference(ptr) => ptr,
            _ => ptr,
        };

        match self.heap.get(ptr) {
            Some(slot) if slot.is_frozen() => Err(FireError::FrozenValue(match &slot.value {
                FireValue::Box(FireBox::String(_)) => {
                    "strings are immutable: build a new one with '..'".to_string()
                }
                value => format!("cannot modify a frozen {}", value_kind_name(value)),
            })),
            Some(_) => Ok(ptr),
            None => Err(FireError::HeapValueNotFound(ptr)),
        }
    }

    /// Freezes the vector, map or object `cell` refers to, and every vector,
    /// map and object reached through its items and fields. From then on any
    /// change to them is an error, through every reference. It does not enter
    /// types, modules, functions, operations or threads; it does nothing to
    /// scalars, to strings (which never change) or to what is already frozen. A frozen value can
    /// never be changed back.
    pub fn freeze(&mut self, cell: &FireCell) -> Result<(), FireError> {
        let mut pending = vec![cell.clone()];

        while let Some(cell) = pending.pop() {
            let ptr = match self.resolve_cell(&cell) {
                FireCell::Reference(ptr) => ptr,
                _ => continue,
            };

            let slot = match self.heap.get_mut(ptr) {
                Some(slot) => slot,
                None => return Err(FireError::HeapValueNotFound(ptr)),
            };

            // Also what ends the walk of a cycle.
            if slot.is_frozen() {
                continue;
            }

            match &slot.value {
                FireValue::Box(FireBox::Vector(vector)) => {
                    pending.extend(vector.values.iter().map(|item| item.value().clone()));
                }
                FireValue::Box(FireBox::Map(map)) => {
                    pending.extend(map.values().map(|item| item.value().clone()));
                }
                FireValue::Box(FireBox::Object(object)) => {
                    pending.extend(object.fields.values().map(|item| item.value().clone()));
                }
                _ => continue,
            }

            slot.freeze();
        }

        Ok(())
    }

    /// Whether `cell` refers to a value that can no longer change: a frozen
    /// vector, map or object, or any string.
    pub fn is_frozen(&self, cell: &FireCell) -> bool {
        match self.resolve_cell(cell) {
            FireCell::Reference(ptr) => self.heap.get(ptr).is_some_and(|slot| slot.is_frozen()),
            _ => false,
        }
    }

    /// Replaces the value at `heap`, unless it is frozen or a string.
    pub fn assign_heap(&mut self, heap: FireHeapPtr, value: FireValue) -> Result<(), FireError> {
        if self.heap.get(heap).is_some_and(|slot| slot.is_frozen()) {
            return self.check_can_modify(heap).map(|_| ());
        }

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
        let params = params
            .iter()
            .map(|param| FireBinded::Mutable(self.resolve_cell(param.value())))
            .collect();
        let t = FireValue::Box(FireBox::Thread(FireThread::new(
            procedure, base, params, state,
        )));
        let tptr = self.create_heap_value(t);
        self.active_threads.insert(tptr);
        tptr
    }

    /// Pushes a value. Whatever place it was read from, the stack only holds
    /// the plain value: const belongs to names, fields and members, and a
    /// reference to the storage of a global is replaced by the global's value.
    pub fn push_thread_binded_stated_cell(
        &mut self,
        thread: FireHeapPtr,
        cell: FireBindedCell,
    ) -> Result<(), FireError> {
        let cell = FireBinded::Mutable(self.resolve_cell(cell.value()));

        self.push_thread_cell(thread, cell)
    }

    /// Pushes a reference to the storage of a global, to assign it
    /// (`StoreHeap`).
    pub fn push_thread_global_storage(
        &mut self,
        thread: FireHeapPtr,
        ptr: FireHeapPtr,
    ) -> Result<(), FireError> {
        self.push_thread_cell(thread, FireBinded::Mutable(FireCell::Reference(ptr)))
    }

    fn push_thread_cell(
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
                        Some(cell) => {
                            *cell = value;
                            Ok(())
                        }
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
        match self.check_frames_limit(thread) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }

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

        // Only what the call needs: cloning the function would copy its whole bytecode.
        let params = match self.get_heap(function_ptr) {
            Some(FireValue::Box(FireBox::Function(function))) => match function {
                FireFunction::Native(_) => None,
                FireFunction::Bytecode(function) => Some(function.params.clone()),
            },
            Some(_) => return Err(FireError::ExpectedFunction),
            None => return Err(FireError::HeapValueNotFound(function_ptr)),
        };

        match params {
            None => {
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

            Some(params) => {
                let args =
                    match self.get_thread_latest_n_binded_stated_cells_cloned(thread, args_count) {
                        Ok(v) => v,
                        Err(e) => return Err(e),
                    };

                match self.pop_thread_stack_n_times(thread, args_count + 1) {
                    Ok(()) => {}
                    Err(e) => return Err(e),
                };

                match params {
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

    /// Starts a native call into Fire code: errors inside it are not
    /// recovered by `try` frames of the first `floor` frames.
    pub fn push_thread_native_call_floor(
        &mut self,
        thread: FireHeapPtr,
        floor: usize,
    ) -> Result<(), FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.native_call_floors.push(floor);
                Ok(())
            }
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    pub fn pop_thread_native_call_floor(&mut self, thread: FireHeapPtr) -> Result<(), FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.native_call_floors.pop();
                Ok(())
            }
            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(thread)),
        }
    }

    /// Drops every frame above the first `frames_len` and every stack value
    /// above the first `stack_len`: the state before a nested call.
    pub fn restore_thread_state(
        &mut self,
        thread: FireHeapPtr,
        frames_len: usize,
        stack_len: usize,
    ) -> Result<(), FireError> {
        match self.get_heap_mut(thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.frames.truncate(frames_len);
                thread.stack.truncate(stack_len);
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

    /// Goes back to the innermost `try` in progress, leaving a failed result
    /// for it on the stack. Returns false, and keeps every frame, when there is
    /// none: the frames tell who called the code that failed.
    pub fn recover_thread_try_error(&mut self, thread: FireHeapPtr) -> Result<bool, FireError> {
        let thread = match self.get_thread_mut(thread) {
            Ok(thread) => thread,
            Err(e) => return Err(e),
        };

        // Frames below the innermost native call floor belong to the code that
        // called the native function: never unwind them from inside the nested
        // call.
        let floor = thread.native_call_floor();

        let try_index = match thread.frames.iter().rposition(|frame| frame.is_try) {
            Some(index) if index >= floor => index,
            _ => return Ok(false),
        };

        let base = thread.frames[try_index].base;

        thread.frames.truncate(try_index);
        thread.stack.truncate(base);
        thread.stack.push(FireBinded::Mutable(FireCell::Nil));
        thread
            .stack
            .push(FireBinded::Mutable(FireCell::Bool(false)));

        Ok(true)
    }

    /// `error`, which no `try` handled, inside one `PositionedError` for each
    /// call in progress on `thread`, the innermost call in the innermost one.
    /// Only the calls above the native call floor count, and at most
    /// `MAX_CALL_POSITIONS` of them.
    pub(crate) fn with_call_positions(&self, thread: FireHeapPtr, error: FireError) -> FireError {
        let thread = match self.get_thread(thread) {
            Ok(thread) => thread,
            Err(_) => return error,
        };

        thread
            .frames
            .iter()
            .skip(thread.native_call_floor())
            .rev()
            .take(MAX_CALL_POSITIONS)
            .filter_map(|frame| frame.call_position.clone())
            .fold(error, FireError::new_positioned_error)
    }

    /// Makes `thread` wait for the thread `target` and marks the native call
    /// it is running to be made again when it wakes up.
    pub(crate) fn wait_for_thread(
        &mut self,
        thread: FireHeapPtr,
        target: FireHeapPtr,
    ) -> Result<(), FireError> {
        if thread == target {
            return Err(FireError::InvalidState(
                "a thread cannot wait for itself".to_string(),
            ));
        }

        match self.get_thread(target) {
            Ok(_) => self.wait_for(thread, target, "a thread"),
            Err(e) => Err(e),
        }
    }

    /// Makes `thread` wait for `resource`, any value but a thread, until
    /// `wake_thread` or `wake_threads` is called with it, and marks the native
    /// call it is running to be made again then.
    pub(crate) fn wait_for_resource(
        &mut self,
        thread: FireHeapPtr,
        resource: FireHeapPtr,
    ) -> Result<(), FireError> {
        match self.get_heap(resource) {
            Some(FireValue::Box(FireBox::Thread(_))) => Err(FireError::InvalidState(
                "a thread is not a resource: use wait_for_thread".to_string(),
            )),
            Some(_) => self.wait_for(thread, resource, "a resource"),
            None => Err(FireError::HeapValueNotFound(resource)),
        }
    }

    /// What `wait_for_thread` and `wait_for_resource` share. `target` was already
    /// checked, and `what` names it in errors.
    fn wait_for(
        &mut self,
        thread: FireHeapPtr,
        target: FireHeapPtr,
        what: &str,
    ) -> Result<(), FireError> {
        // Hooks are called directly by an instruction, without a frame.
        let in_native_call = match self.get_thread_latest_frame(thread) {
            Ok(frame) => matches!(
                self.get_heap(frame.procedure),
                Some(FireValue::Box(
                    FireBox::Function(FireFunction::Native(_))
                        | FireBox::Operation(FireOperation::Native(_))
                ))
            ),
            Err(e) => return Err(e),
        };

        let thread = match self.get_thread_mut(thread) {
            Ok(thread) => thread,
            Err(e) => return Err(e),
        };

        // No scheduler runs until the native function returns, so no other
        // thread would ever end the wait.
        if !thread.native_call_floors.is_empty() {
            return Err(FireError::InvalidState(format!(
                "cannot wait for {what} inside a function called by native code: no other thread runs until it returns"
            )));
        }

        if !in_native_call {
            return Err(FireError::InvalidState(format!(
                "only a native function or operation can wait for {what}, not a hook"
            )));
        }

        thread.state = FireThreadState::Waiting(target);
        thread.repeat_native_call = true;

        Ok(())
    }

    /// Whether the native call `thread` just made has to be repeated; the mark
    /// is cleared.
    pub(crate) fn take_repeat_native_call(
        &mut self,
        thread: FireHeapPtr,
    ) -> Result<bool, FireError> {
        self.get_thread_mut(thread)
            .map(|thread| std::mem::take(&mut thread.repeat_native_call))
    }

    /// Fails if one more call on `thread` would pass the limit.
    pub(crate) fn check_frames_limit(&self, thread: FireHeapPtr) -> Result<(), FireError> {
        match self.get_thread(thread) {
            Ok(thread) if thread.frames.len() >= self.max_frames => Err(FireError::StackOverflow),
            Ok(_) => Ok(()),
            Err(e) => Err(e),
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

    /// Wakes one of the active threads waiting for `resource`, any of them.
    /// Whether there was one.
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

    /// Wakes every active thread waiting for `resource`. How many there were.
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
        // Loading runs the source, which may collect; nothing else refers to
        // the arguments yet.
        let mut added_pins = Vec::new();

        for arg in &args {
            if let FireCell::Reference(ptr) = arg.value() {
                if self.pinned.insert(*ptr) {
                    added_pins.push(*ptr);
                }
            }
        }

        let loaded = self.load_function_from_source_using(source, using_unit, position_id);

        for ptr in added_pins {
            self.pinned.remove(&ptr);
        }

        let (function_ptr, unit) = match loaded {
            Ok(result) => result,
            Err(e) => return Err(e),
        };

        match self.run_isolated_with_args(function_ptr, &unit, args) {
            Ok(result) => Ok(result),
            Err(e) => Err(e),
        }
    }
}

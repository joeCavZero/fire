use crate::core::FireBox;
use crate::core::binding::*;
use crate::core::cell::*;
use crate::core::env::*;
use crate::core::utils::*;
use crate::core::value::*;
use crate::core::*;

pub struct FireNativeFunctionCallContext<'a> {
    env: &'a mut FireEnv,
    thread: FireHeapPtr,
    unit: &'a FireUnit,
    args: Vec<FireBindedCell>,
}

impl<'a> FireNativeFunctionCallContext<'a> {
    pub fn new(
        env: &'a mut FireEnv,
        thread: FireHeapPtr,
        unit: &'a FireUnit,
        args: Vec<FireBindedCell>,
    ) -> Self {
        Self {
            env,
            thread,
            unit,
            args,
        }
    }

    pub fn env(&self) -> &FireEnv {
        self.env
    }

    pub fn env_mut(&mut self) -> &mut FireEnv {
        self.env
    }

    pub fn unit(&self) -> &FireUnit {
        self.unit
    }

    pub fn thread(&self) -> FireHeapPtr {
        self.thread
    }

    pub fn set_current_thread_state(&mut self, state: FireThreadState) -> Result<(), FireError> {
        match self.env.get_heap_mut(self.thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.state = state;
                Ok(())
            }

            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(self.thread)),
        }
    }

    /// Waits for the thread `ptr` to be done (finished, failed or cancelled):
    /// the native call in progress is made again then, with the same arguments,
    /// and can read the result. Return right after calling this; the value
    /// returned this time is ignored. Only call this when `ptr` is not done yet,
    /// or the native call would be repeated forever.
    ///
    /// Fails inside `call_function_sync`, where no other thread can run, and
    /// in an operator or call hook, which is not a call that can be repeated.
    pub fn wait_for_thread(&mut self, ptr: FireHeapPtr) -> Result<(), FireError> {
        self.env.wait_for_thread(self.thread, ptr)
    }

    /// Waits for the value `ptr`, which is not a thread, until some native code
    /// calls `env_mut().wake_thread(ptr)` or `wake_threads(ptr)`: the native call
    /// in progress is made again then, with the same arguments. Another thread
    /// may have been faster, so it has to check again and may wait again.
    /// Return right after calling this; the value returned this time is ignored.
    ///
    /// Fails where `wait_for_thread` does. If every thread ends up waiting, the
    /// run fails with a deadlock error.
    pub fn wait_for_resource(&mut self, ptr: FireHeapPtr) -> Result<(), FireError> {
        self.env.wait_for_resource(self.thread, ptr)
    }

    pub fn yield_now(&mut self) -> Result<(), FireError> {
        match self.env.get_heap_mut(self.thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.quantum = 0;
                Ok(())
            }

            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(self.thread)),
        }
    }

    pub fn get_arg_cell(&self, arg: usize) -> Option<&FireBindedCell> {
        self.args.get(arg)
    }

    pub fn args_len(&self) -> usize {
        self.args.len()
    }

    pub fn get_arg_cell_mut(&mut self, arg: usize) -> Option<&mut FireBindedCell> {
        self.args.get_mut(arg)
    }

    pub fn get_value(&self, ptr: FireHeapPtr) -> Option<&FireValue> {
        self.env.get_heap(ptr)
    }

    /// The value at `ptr`, to change it. A frozen value is refused with
    /// `FireError::FrozenValue`.
    pub fn get_value_mut(&mut self, ptr: FireHeapPtr) -> Result<&mut FireValue, FireError> {
        self.env.modify_heap(ptr)
    }

    pub fn get_arg_value(&self, arg: usize) -> Option<FireBinded<&FireValue>> {
        match self.args.get(arg) {
            Some(FireBinded::Mutable(FireCell::Reference(ptr))) => {
                self.env.get_heap(*ptr).map(FireBinded::Mutable)
            }

            Some(FireBinded::Immutable(FireCell::Reference(ptr))) => {
                self.env.get_heap(*ptr).map(FireBinded::Immutable)
            }

            _ => None,
        }
    }

    /// The value argument `arg` refers to, to change it. A frozen value is
    /// refused with `FireError::FrozenValue`; an argument that is missing or
    /// is a scalar, with `FireError::ExpectedReference`.
    pub fn get_arg_value_mut(&mut self, arg: usize) -> Result<&mut FireValue, FireError> {
        match self.args.get(arg) {
            Some(cell) => modify_cell(self.env, cell),
            None => Err(FireError::ExpectedReference),
        }
    }

    pub fn create_value(&mut self, value: FireValue) -> FireHeapPtr {
        self.env.create_heap_value(value)
    }

    pub fn create_box(&mut self, value: FireBox) -> FireHeapPtr {
        self.env.create_heap_value(FireValue::Box(value))
    }

    pub fn create_box_cell(&mut self, value: FireBox) -> FireCell {
        FireCell::Reference(self.create_box(value))
    }

    pub fn create_mutable_box_binded_cell(&mut self, value: FireBox) -> FireBindedCell {
        FireBinded::Mutable(self.create_box_cell(value))
    }

    pub fn create_immutable_box_binded_cell(&mut self, value: FireBox) -> FireBindedCell {
        FireBinded::Immutable(self.create_box_cell(value))
    }

    pub fn load_fireuin_function_from_source(
        &mut self,
        source: &str,
        position_id: usize,
    ) -> Result<FireHeapPtr, FireError> {
        let using_unit = (*self.unit).clone();

        match self
            .env
            .load_function_from_source_using(source, &using_unit, position_id)
        {
            Ok((function, _unit)) => Ok(function),
            Err(e) => Err(e),
        }
    }

    pub fn run_fireuin_function_from_source(
        &mut self,
        source: &str,
        args: Vec<FireBindedCell>,
        position_id: usize,
    ) -> Result<FireBindedCell, FireError> {
        let using_unit = (*self.unit).clone();

        match self
            .env
            .run_function_from_source_using(source, &using_unit, args, position_id)
        {
            Ok(result) => Ok(result),
            Err(e) => Err(e),
        }
    }
}

fn modify_cell<'a>(
    env: &'a mut FireEnv,
    cell: &FireBindedCell,
) -> Result<&'a mut FireValue, FireError> {
    match cell.value() {
        FireCell::Reference(ptr) => env.modify_heap(*ptr),
        _ => Err(FireError::ExpectedReference),
    }
}

pub struct FireNativeOperationCallContext<'a> {
    env: &'a mut FireEnv,
    thread: FireHeapPtr,
    unit: &'a FireUnit,
    left: FireBindedCell,
    right: FireBindedCell,
}

impl<'a> FireNativeOperationCallContext<'a> {
    pub fn new(
        env: &'a mut FireEnv,
        thread: FireHeapPtr,
        unit: &'a FireUnit,
        left: FireBindedCell,
        right: FireBindedCell,
    ) -> Self {
        Self {
            env,
            thread,
            unit,
            left,
            right,
        }
    }

    pub fn env(&self) -> &FireEnv {
        self.env
    }

    pub fn env_mut(&mut self) -> &mut FireEnv {
        self.env
    }

    pub fn unit(&self) -> &FireUnit {
        self.unit
    }

    pub fn thread(&self) -> FireHeapPtr {
        self.thread
    }

    pub fn set_current_thread_state(&mut self, state: FireThreadState) -> Result<(), FireError> {
        match self.env.get_heap_mut(self.thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.state = state;
                Ok(())
            }

            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(self.thread)),
        }
    }

    /// Waits for the thread `ptr` to be done (finished, failed or cancelled):
    /// the native call in progress is made again then, with the same arguments,
    /// and can read the result. Return right after calling this; the value
    /// returned this time is ignored. Only call this when `ptr` is not done yet,
    /// or the native call would be repeated forever.
    ///
    /// Fails inside `call_function_sync`, where no other thread can run, and
    /// in an operator or call hook, which is not a call that can be repeated.
    pub fn wait_for_thread(&mut self, ptr: FireHeapPtr) -> Result<(), FireError> {
        self.env.wait_for_thread(self.thread, ptr)
    }

    /// Waits for the value `ptr`, which is not a thread, until some native code
    /// calls `env_mut().wake_thread(ptr)` or `wake_threads(ptr)`: the native call
    /// in progress is made again then, with the same arguments. Another thread
    /// may have been faster, so it has to check again and may wait again.
    /// Return right after calling this; the value returned this time is ignored.
    ///
    /// Fails where `wait_for_thread` does. If every thread ends up waiting, the
    /// run fails with a deadlock error.
    pub fn wait_for_resource(&mut self, ptr: FireHeapPtr) -> Result<(), FireError> {
        self.env.wait_for_resource(self.thread, ptr)
    }

    pub fn yield_now(&mut self) -> Result<(), FireError> {
        match self.env.get_heap_mut(self.thread) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                thread.quantum = 0;
                Ok(())
            }

            Some(_) => Err(FireError::ExpectedThread),
            None => Err(FireError::ThreadNotFound(self.thread)),
        }
    }

    pub fn get_left_cell(&self) -> &FireBindedCell {
        &self.left
    }

    pub fn get_left_cell_mut(&mut self) -> &mut FireBindedCell {
        &mut self.left
    }

    pub fn get_right_cell(&self) -> &FireBindedCell {
        &self.right
    }

    pub fn get_right_cell_mut(&mut self) -> &mut FireBindedCell {
        &mut self.right
    }

    pub fn get_value(&self, ptr: FireHeapPtr) -> Option<&FireValue> {
        self.env.get_heap(ptr)
    }

    /// The value at `ptr`, to change it. A frozen value is refused with
    /// `FireError::FrozenValue`.
    pub fn get_value_mut(&mut self, ptr: FireHeapPtr) -> Result<&mut FireValue, FireError> {
        self.env.modify_heap(ptr)
    }

    pub fn get_left_value(&self) -> Option<FireBinded<&FireValue>> {
        match &self.left {
            FireBinded::Mutable(FireCell::Reference(ptr)) => {
                self.env.get_heap(*ptr).map(FireBinded::Mutable)
            }

            FireBinded::Immutable(FireCell::Reference(ptr)) => {
                self.env.get_heap(*ptr).map(FireBinded::Immutable)
            }

            _ => None,
        }
    }

    /// The value the left operand refers to, to change it. A frozen value is
    /// refused with `FireError::FrozenValue`, a scalar with
    /// `FireError::ExpectedReference`.
    pub fn get_left_value_mut(&mut self) -> Result<&mut FireValue, FireError> {
        modify_cell(self.env, &self.left)
    }

    pub fn get_right_value(&self) -> Option<FireBinded<&FireValue>> {
        match &self.right {
            FireBinded::Mutable(FireCell::Reference(ptr)) => {
                self.env.get_heap(*ptr).map(FireBinded::Mutable)
            }

            FireBinded::Immutable(FireCell::Reference(ptr)) => {
                self.env.get_heap(*ptr).map(FireBinded::Immutable)
            }

            _ => None,
        }
    }

    /// The value the right operand refers to, to change it. A frozen value is
    /// refused with `FireError::FrozenValue`, a scalar with
    /// `FireError::ExpectedReference`.
    pub fn get_right_value_mut(&mut self) -> Result<&mut FireValue, FireError> {
        modify_cell(self.env, &self.right)
    }

    pub fn create_value(&mut self, value: FireValue) -> FireHeapPtr {
        self.env.create_heap_value(value)
    }

    pub fn create_box(&mut self, value: FireBox) -> FireHeapPtr {
        self.env.create_heap_value(FireValue::Box(value))
    }

    pub fn create_box_cell(&mut self, value: FireBox) -> FireCell {
        FireCell::Reference(self.create_box(value))
    }

    pub fn create_mutable_box_binded_cell(&mut self, value: FireBox) -> FireBindedCell {
        FireBinded::Mutable(self.create_box_cell(value))
    }

    pub fn create_immutable_box_binded_cell(&mut self, value: FireBox) -> FireBindedCell {
        FireBinded::Immutable(self.create_box_cell(value))
    }

    pub fn load_fireuin_function_from_source(
        &mut self,
        source: &str,
        position_id: usize,
    ) -> Result<FireHeapPtr, FireError> {
        let using_unit = (*self.unit).clone();

        match self
            .env
            .load_function_from_source_using(source, &using_unit, position_id)
        {
            Ok((function, _unit)) => Ok(function),
            Err(e) => Err(e),
        }
    }

    pub fn run_fireuin_function_from_source(
        &mut self,
        source: &str,
        args: Vec<FireBindedCell>,
        position_id: usize,
    ) -> Result<FireBindedCell, FireError> {
        let using_unit = (*self.unit).clone();

        match self
            .env
            .run_function_from_source_using(source, &using_unit, args, position_id)
        {
            Ok(result) => Ok(result),
            Err(e) => Err(e),
        }
    }
}

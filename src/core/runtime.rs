use crate::core::*;

pub fn step_thread(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    unit: &FireUnit,
) -> Result<Option<FireBindedCell>, FireError> {
    let (
        frame_program_counter,
        frame_base,
        frame_function_ptr,
        frame_params_count,
        frame_call_position,
    ) = match env.get_heap(thread) {
        Some(FireValue::Box(FireBox::Thread(thread))) => {
            if let Some(last_frame) = thread.frames.last() {
                (
                    last_frame.program_counter,
                    last_frame.base,
                    last_frame.procedure,
                    last_frame.params_count,
                    last_frame.call_position.clone(),
                )
            } else {
                return Ok(None);
            }
        }

        Some(_) => {
            return Err(FireError::ExpectedThread);
        }

        None => {
            return Err(FireError::ThreadNotFound(thread));
        }
    };

    let (ntv_opt, should_end_frame, instruction, instruction_position, constant): (
        Option<FireNativeCallable>,
        bool,
        FireInstruction,
        FirePosition,
        Option<FireValue>,
    ) = match env.get_heap(frame_function_ptr) {
        Some(FireValue::Box(FireBox::Function(func))) => match func {
            FireFunction::Bytecode(func_btc) => {
                let instr = match func_btc.bytecode.get(frame_program_counter) {
                    Some(i) => i.clone(),
                    None => {
                        return Ok(None);
                    }
                };

                let instr_pos = match func_btc.positions.get(frame_program_counter) {
                    Some(i) => i.clone(),
                    None => {
                        return Ok(None);
                    }
                };

                let constant = match instr {
                    FireInstruction::PushConst(const_index) => {
                        match func_btc.consts.get(const_index) {
                            Some(v) => Some(v.clone()),
                            None => {
                                return Err(FireError::IndexOutOfBounds {
                                    index: const_index,
                                    len: func_btc.consts.len(),
                                });
                            }
                        }
                    }

                    _ => None,
                };

                (None, false, instr, instr_pos, constant)
            }

            FireFunction::Native(func_ntv) => {
                let position = match frame_call_position.clone() {
                    Some(position) => position,
                    None => FirePosition::new(0, 0, None),
                };

                (
                    Some(FireNativeCallable::Function(func_ntv.clone())),
                    false,
                    FireInstruction::FunctionCall(frame_params_count),
                    position,
                    None,
                )
            }
        },
        Some(FireValue::Box(FireBox::Operation(operation))) => match operation {
            FireOperation::Bytecode(operation_btc) => {
                let instr = match operation_btc.bytecode.get(frame_program_counter) {
                    Some(i) => i.clone(),
                    None => {
                        return Ok(None);
                    }
                };

                let instr_pos = match operation_btc.positions.get(frame_program_counter) {
                    Some(i) => i.clone(),
                    None => {
                        return Ok(None);
                    }
                };

                let constant = match instr {
                    FireInstruction::PushConst(const_index) => {
                        match operation_btc.consts.get(const_index) {
                            Some(v) => Some(v.clone()),
                            None => {
                                return Err(FireError::IndexOutOfBounds {
                                    index: const_index,
                                    len: operation_btc.consts.len(),
                                });
                            }
                        }
                    }

                    _ => None,
                };

                (None, false, instr, instr_pos, constant)
            }

            FireOperation::Native(operation_ntv) => {
                let position = match frame_call_position.clone() {
                    Some(position) => position,
                    None => FirePosition::new(0, 0, None),
                };

                (
                    Some(FireNativeCallable::Operation(operation_ntv.clone())),
                    false,
                    FireInstruction::OperationCall,
                    position,
                    None,
                )
            }
        },
        Some(_) => {
            return Err(FireError::ExpectedFunction);
        }
        None => {
            return Err(FireError::HeapValueNotFound(frame_function_ptr));
        }
    };

    match ntv_opt {
        Some(ntv_call) => {
            let args = match env
                .get_thread_latest_n_binded_stated_cells_cloned(thread, frame_params_count)
            {
                Ok(args) => {
                    let mut fargs: Vec<FireBindedCell> = Vec::new();
                    for a in args {
                        match a {
                            FireBinded::Immutable(s) => fargs.push(FireBinded::Immutable(s)),
                            FireBinded::Mutable(s) => fargs.push(FireBinded::Mutable(s)),
                        }
                    }
                    fargs
                }
                Err(e) => {
                    return Err(e.push(FireError::ExpectedFunction));
                }
            };

            let mut ctx = FireNativeFunctionCallContext::new(env, thread, unit, args.clone());

            let ret = match ntv_call {
                FireNativeCallable::Function(ntv_fn) => match ntv_fn.call(&mut ctx) {
                    Ok(ret) => ret,
                    Err(e) => {
                        let e = e.push(FireError::CannotCallValue(
                            "native function call failed".to_string(),
                        ));

                        match env.recover_thread_try_error(thread) {
                            Ok(true) => return Ok(None),
                            Ok(false) => {
                                return Err(FireError::PositionedError {
                                    error: Box::new(e),
                                    position: instruction_position,
                                });
                            }
                            Err(recover_error) => {
                                return Err(FireError::PositionedError {
                                    error: Box::new(recover_error),
                                    position: instruction_position,
                                });
                            }
                        }
                    }
                },

                FireNativeCallable::Operation(ntv_oper) => {
                    let left = match args.get(0) {
                        Some(arg) => arg.clone(),
                        None => FireBinded::Mutable(FireCell::Nil),
                    };

                    let right = match args.get(1) {
                        Some(arg) => arg.clone(),
                        None => FireBinded::Mutable(FireCell::Nil),
                    };

                    let mut ctx =
                        FireNativeOperationCallContext::new(env, thread, unit, left, right);

                    match ntv_oper.call(&mut ctx) {
                        Ok(ret) => ret,
                        Err(e) => {
                            let e = e.push(FireError::CannotCallValue(
                                "native operation call failed".to_string(),
                            ));

                            match env.recover_thread_try_error(thread) {
                                Ok(true) => return Ok(None),
                                Ok(false) => {
                                    return Err(FireError::PositionedError {
                                        error: Box::new(e),
                                        position: instruction_position,
                                    });
                                }
                                Err(recover_error) => {
                                    return Err(FireError::PositionedError {
                                        error: Box::new(recover_error),
                                        position: instruction_position,
                                    });
                                }
                            }
                        }
                    }
                }
            };

            let frame = match env.pop_thread_frame(thread) {
                Ok(frame) => frame,
                Err(e) => {
                    return Err(e.push(FireError::ExpectedFunction));
                }
            };

            match env.truncate_thread_stack(thread, frame.base) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed to truncate stack after native function call".to_string(),
                    )));
                }
            }

            match env.get_thread_frames_len(thread) {
                Ok(frames_len) => {
                    let r = match ret {
                        FireBinded::Immutable(c) => FireBinded::Immutable(c),
                        FireBinded::Mutable(c) => FireBinded::Mutable(c),
                    };
                    if frames_len == 0 {
                        return Ok(Some(r));
                    }

                    match env.push_thread_binded_stated_cell(thread, r) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidState(
                                "failed to push native function return value".to_string(),
                            )));
                        }
                    }

                    if frame.is_try {
                        match env.push_thread_binded_stated_cell(
                            thread,
                            FireBinded::Mutable(FireCell::Bool(true)),
                        ) {
                            Ok(()) => {}
                            Err(e) => {
                                return Err(e.push(FireError::InvalidState(
                                    "failed to push try success flag after native function call"
                                        .to_string(),
                                )));
                            }
                        }
                    }

                    return Ok(None);
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidState(
                        "failed to get frame length after native function call".to_string(),
                    )));
                }
            }
        }
        None => {
            if should_end_frame {
                return Ok(None);
            }

            match env.get_heap_mut(thread) {
                Some(FireValue::Box(FireBox::Thread(thread))) => {
                    if let Some(last_frame) = thread.frames.last_mut() {
                        last_frame.program_counter = match last_frame.program_counter.checked_add(1)
                        {
                            Some(r) => r,
                            None => return Err(FireError::ArithmeticOverflow),
                        };
                    } else {
                        return Ok(None);
                    }
                }
                Some(_) => return Err(FireError::ExpectedThread),
                None => return Err(FireError::ThreadNotFound(thread)),
            }

            match execute_instruction(
                instruction.clone(),
                instruction_position.clone(),
                constant,
                thread,
                frame_base,
                env,
                unit,
            ) {
                Ok(res) => match res {
                    Some(ret) => {
                        let frame = match env.pop_thread_frame(thread) {
                            Ok(frame) => frame,
                            Err(e) => {
                                return Err(e.push(FireError::PositionedError {
                                    error: Box::new(FireError::InvalidInstruction(instruction)),
                                    position: instruction_position,
                                }));
                            }
                        };

                        match env.truncate_thread_stack(thread, frame.base) {
                            Ok(()) => {}
                            Err(e) => {
                                return Err(e.push(FireError::InvalidInstruction(instruction)));
                            }
                        }

                        match env.get_thread_frames_len(thread) {
                            Ok(frames_len) => {
                                if frames_len == 0 {
                                    return Ok(Some(ret));
                                }

                                match env.push_thread_binded_stated_cell(thread, ret) {
                                    Ok(()) => {}
                                    Err(e) => {
                                        return Err(
                                            e.push(FireError::InvalidInstruction(instruction))
                                        );
                                    }
                                }

                                if frame.is_try {
                                    match env.push_thread_binded_stated_cell(
                                        thread,
                                        FireBinded::Mutable(FireCell::Bool(true)),
                                    ) {
                                        Ok(()) => {}
                                        Err(e) => {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }
                                    }
                                }
                            }

                            Err(e) => {
                                return Err(e.push(FireError::InvalidInstruction(instruction)));
                            }
                        }
                    }

                    None => {}
                },

                Err(e) => match env.recover_thread_try_error(thread) {
                    Ok(recovered) => {
                        if !recovered {
                            return Err(FireError::PositionedError {
                                error: Box::new(e),
                                position: instruction_position,
                            });
                        }
                    }

                    Err(e) => {
                        return Err(FireError::PositionedError {
                            error: Box::new(e),
                            position: instruction_position,
                        });
                    }
                },
            };
        }
    }

    Ok(None)
}

/// Calls `callable` with `args` from native code and runs it to completion on
/// `thread`. An error raised by the called code (and not handled by a `try`
/// inside it) unwinds only the frames of this call, restores the thread's
/// stack and comes back as `Err`, so the native function can return it and a
/// `try` around the native call handles it like any other error.
pub fn call_function_sync(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    unit: &FireUnit,
    callable: FireBindedCell,
    args: Vec<FireBindedCell>,
) -> Result<FireBindedCell, FireError> {
    let initial_frames_len = match env.get_thread_frames_len(thread) {
        Ok(len) => len,
        Err(e) => return Err(e),
    };

    let initial_stack_len = match env.get_thread_stack_len(thread) {
        Ok(len) => len,
        Err(e) => return Err(e),
    };

    match env.push_thread_native_call_floor(thread, initial_frames_len) {
        Ok(()) => {}
        Err(e) => return Err(e),
    }

    let result = run_nested_call(env, thread, unit, callable, args, initial_frames_len);

    if result.is_err() {
        match env.restore_thread_state(thread, initial_frames_len, initial_stack_len) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
    }

    match env.pop_thread_native_call_floor(thread) {
        Ok(()) => {}
        Err(e) => return Err(e),
    }

    result
}

fn run_nested_call(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    unit: &FireUnit,
    callable: FireBindedCell,
    args: Vec<FireBindedCell>,
    initial_frames_len: usize,
) -> Result<FireBindedCell, FireError> {
    match env.push_thread_binded_stated_cell(thread, callable) {
        Ok(()) => {}

        Err(e) => return Err(e),
    }

    for arg in &args {
        match env.push_thread_binded_stated_cell(thread, arg.clone()) {
            Ok(()) => {}

            Err(e) => return Err(e),
        }
    }

    match execute_callable_call(
        env,
        thread,
        unit,
        args.len(),
        false,
        None,
        FireInstruction::FunctionCall(args.len()),
    ) {
        Ok(()) => {}

        Err(e) => return Err(e),
    }

    loop {
        let frames_len = match env.get_thread_frames_len(thread) {
            Ok(len) => len,

            Err(e) => return Err(e),
        };

        if frames_len <= initial_frames_len {
            break;
        }

        match step_thread(env, thread, unit) {
            Ok(_) => {}

            Err(e) => return Err(e),
        }
    }

    let result = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
        Ok(result) => result,

        Err(e) => return Err(e),
    };

    match env.pop_thread_stack_n_times(thread, 1) {
        Ok(()) => {}

        Err(e) => return Err(e),
    }

    Ok(result)
}

enum FireNativeCallable {
    Function(FireNativeFunction),
    Operation(FireNativeOperation),
}

#[derive(Clone, Copy)]
enum NumericBinaryOperation {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Remainder,
}

fn apply_float32_operation(
    left: f32,
    right: f32,
    operation: NumericBinaryOperation,
) -> Option<FireCell> {
    match operation {
        NumericBinaryOperation::Add => Some(FireCell::Float32(left + right)),
        NumericBinaryOperation::Subtract => Some(FireCell::Float32(left - right)),
        NumericBinaryOperation::Multiply => Some(FireCell::Float32(left * right)),
        NumericBinaryOperation::Divide => {
            if right == 0.0 {
                None
            } else {
                Some(FireCell::Float32(left / right))
            }
        }
        NumericBinaryOperation::Power => Some(FireCell::Float32(left.powf(right))),
        NumericBinaryOperation::Remainder => {
            if right == 0.0 {
                None
            } else {
                Some(FireCell::Float32(left % right))
            }
        }
    }
}

fn apply_float64_operation(
    left: f64,
    right: f64,
    operation: NumericBinaryOperation,
) -> Option<FireCell> {
    match operation {
        NumericBinaryOperation::Add => Some(FireCell::Float64(left + right)),
        NumericBinaryOperation::Subtract => Some(FireCell::Float64(left - right)),
        NumericBinaryOperation::Multiply => Some(FireCell::Float64(left * right)),
        NumericBinaryOperation::Divide => {
            if right == 0.0 {
                None
            } else {
                Some(FireCell::Float64(left / right))
            }
        }
        NumericBinaryOperation::Power => Some(FireCell::Float64(left.powf(right))),
        NumericBinaryOperation::Remainder => {
            if right == 0.0 {
                None
            } else {
                Some(FireCell::Float64(left % right))
            }
        }
    }
}

fn apply_int_operation(
    left: isize,
    right: isize,
    operation: NumericBinaryOperation,
) -> Option<FireCell> {
    let value = match operation {
        NumericBinaryOperation::Add => left.checked_add(right),
        NumericBinaryOperation::Subtract => left.checked_sub(right),
        NumericBinaryOperation::Multiply => left.checked_mul(right),
        NumericBinaryOperation::Divide => left.checked_div(right),
        // A negative exponent would need a float result: no implicit conversion.
        NumericBinaryOperation::Power => match u32::try_from(right) {
            Ok(exponent) => left.checked_pow(exponent),
            Err(_) => None,
        },
        NumericBinaryOperation::Remainder => left.checked_rem(right),
    };

    match value {
        Some(value) => Some(FireCell::Int(value)),
        None => None,
    }
}

fn apply_uint_operation(
    left: usize,
    right: usize,
    operation: NumericBinaryOperation,
) -> Option<FireCell> {
    let value = match operation {
        NumericBinaryOperation::Add => left.checked_add(right),
        NumericBinaryOperation::Subtract => left.checked_sub(right),
        NumericBinaryOperation::Multiply => left.checked_mul(right),
        NumericBinaryOperation::Divide => left.checked_div(right),
        NumericBinaryOperation::Power => match u32::try_from(right) {
            Ok(exponent) => left.checked_pow(exponent),
            Err(_) => None,
        },
        NumericBinaryOperation::Remainder => left.checked_rem(right),
    };

    match value {
        Some(value) => Some(FireCell::Uint(value)),
        None => None,
    }
}

fn apply_byte_operation(
    left: u8,
    right: u8,
    operation: NumericBinaryOperation,
) -> Option<FireCell> {
    let value = match operation {
        NumericBinaryOperation::Add => left.checked_add(right),
        NumericBinaryOperation::Subtract => left.checked_sub(right),
        NumericBinaryOperation::Multiply => left.checked_mul(right),
        NumericBinaryOperation::Divide => left.checked_div(right),
        NumericBinaryOperation::Power => left.checked_pow(right as u32),
        NumericBinaryOperation::Remainder => left.checked_rem(right),
    };

    match value {
        Some(value) => Some(FireCell::Byte(value)),
        None => None,
    }
}

/// Arithmetic on two numeric cells of the same type. Mixed types are rejected
/// before this is called (no implicit conversion). `None` means the operation
/// failed (overflow, division by zero, negative integer exponent).
fn binary_numeric_cells(
    left: &FireCell,
    right: &FireCell,
    operation: NumericBinaryOperation,
) -> Option<FireCell> {
    match (left, right) {
        (FireCell::Float64(left), FireCell::Float64(right)) => {
            apply_float64_operation(*left, *right, operation)
        }
        (FireCell::Float32(left), FireCell::Float32(right)) => {
            apply_float32_operation(*left, *right, operation)
        }
        (FireCell::Int(left), FireCell::Int(right)) => {
            apply_int_operation(*left, *right, operation)
        }
        (FireCell::Uint(left), FireCell::Uint(right)) => {
            apply_uint_operation(*left, *right, operation)
        }
        (FireCell::Byte(left), FireCell::Byte(right)) => {
            apply_byte_operation(*left, *right, operation)
        }

        _ => None,
    }
}

fn numeric_operation_symbol(operation: NumericBinaryOperation) -> &'static str {
    match operation {
        NumericBinaryOperation::Add => "+",
        NumericBinaryOperation::Subtract => "-",
        NumericBinaryOperation::Multiply => "*",
        NumericBinaryOperation::Divide => "/",
        NumericBinaryOperation::Power => "**",
        NumericBinaryOperation::Remainder => "%",
    }
}

/// The type name of a numeric cell, or `None` when the cell is not a number.
fn numeric_kind_name(cell: &FireCell) -> Option<&'static str> {
    match cell {
        FireCell::Int(_) => Some("int"),
        FireCell::Uint(_) => Some("uint"),
        FireCell::Byte(_) => Some("byte"),
        FireCell::Float32(_) => Some("f32"),
        FireCell::Float64(_) => Some("f64"),
        _ => None,
    }
}

/// A numeric cell written as a Fire literal of its type: `1`, `1u`, `255b`,
/// `1.5f32`, `1.5`.
fn numeric_literal_text(cell: &FireCell) -> String {
    match cell {
        FireCell::Int(value) => format!("{}", value),
        FireCell::Uint(value) => format!("{}u", value),
        FireCell::Byte(value) => format!("{}b", value),
        FireCell::Float32(value) => format!("{:?}f32", value),
        FireCell::Float64(value) => format!("{:?}", value),
        other => format!("{:?}", other),
    }
}

/// The values a numeric type holds, for overflow messages.
fn numeric_range_text(cell: &FireCell) -> String {
    match cell {
        FireCell::Int(_) => format!("{} to {}", isize::MIN, isize::MAX),
        FireCell::Uint(_) => format!("0u to {}u", usize::MAX),
        FireCell::Byte(_) => "0b to 255b".to_string(),
        _ => "its range".to_string(),
    }
}

fn is_zero_cell(cell: &FireCell) -> bool {
    match cell {
        FireCell::Int(value) => *value == 0,
        FireCell::Uint(value) => *value == 0,
        FireCell::Byte(value) => *value == 0,
        FireCell::Float32(value) => *value == 0.0,
        FireCell::Float64(value) => *value == 0.0,
        _ => false,
    }
}

/// Why `binary_numeric_cells` gave no result for two numbers of the same type:
/// a division or remainder by zero, or a result outside the type's range.
fn failed_numeric_operation_error(
    left: &FireCell,
    right: &FireCell,
    operation: NumericBinaryOperation,
) -> FireError {
    let kind = numeric_kind_name(left).unwrap_or("number");
    let expression = format!(
        "{} {} {}",
        numeric_literal_text(left),
        numeric_operation_symbol(operation),
        numeric_literal_text(right)
    );

    let divides = match operation {
        NumericBinaryOperation::Divide | NumericBinaryOperation::Remainder => true,
        _ => false,
    };

    if divides && is_zero_cell(right) {
        let what = match operation {
            NumericBinaryOperation::Remainder => "remainder of a division by zero",
            _ => "division by zero",
        };

        return FireError::DivisionByZero(format!(
            "{}: {} (both {}); check the divisor first",
            what, expression, kind
        ));
    }

    let hint = match left {
        FireCell::Uint(_) | FireCell::Byte(_) => {
            "; convert the operands to int first (e.g. 'x as int')"
        }
        _ => "",
    };

    FireError::NumericOverflow(format!(
        "arithmetic overflow: the result of {} (both {}) does not fit in {}, which holds {}{}",
        expression,
        kind,
        kind,
        numeric_range_text(left),
        hint
    ))
}

/// Error for a built-in unary operator applied to a value it does not support,
/// with no custom operation to handle it.
fn unsupported_unary_operation(
    env: &FireEnv,
    thread: FireHeapPtr,
    operator: &str,
    instruction: FireInstruction,
) -> FireError {
    let cell = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
        Ok(cell) => cell,
        Err(e) => return e.push(FireError::InvalidInstruction(instruction)),
    };

    let value = match env.get_value_from_cell(cell.value().clone()) {
        Ok(value) => value,
        Err(e) => return e.push(FireError::InvalidInstruction(instruction)),
    };

    let kind = value_kind_name(&value);

    let hint = match (operator, kind) {
        ("!", "int") | ("!", "uint") | ("!", "byte") | ("!", "f32") | ("!", "f64") => {
            "; '!' only negates bools, compare instead (e.g. 'x == 0'); there are no bitwise operators"
        }
        ("!", _) => "; '!' only negates bools",
        ("-", "uint") | ("-", "byte") => {
            "; uint and byte have no negative values, convert first (e.g. '-(x as int)')"
        }
        ("-", _) => "; unary '-' only negates int, f32 and f64",
        _ => "",
    };

    FireError::UnsupportedOperation(format!(
        "cannot apply unary '{}' to {}{}",
        operator, kind, hint
    ))
}

/// Error for two numbers of different types: Fire never converts implicitly.
fn mixed_numeric_error(operator: &str, left: &FireCell, right: &FireCell) -> Option<FireError> {
    let (left_kind, right_kind) = match (numeric_kind_name(left), numeric_kind_name(right)) {
        (Some(left_kind), Some(right_kind)) => (left_kind, right_kind),
        _ => return None,
    };

    if left_kind == right_kind {
        return None;
    }

    Some(FireError::NoImplicitConversion(format!(
        "cannot apply '{}' to {} and {}: there is no implicit conversion, convert one side with 'as' (e.g. 'x as {}')",
        operator, left_kind, right_kind, left_kind
    )))
}

fn mixed_numeric_value_error(
    operator: &str,
    left: &FireValue,
    right: &FireValue,
) -> Option<FireError> {
    match (left, right) {
        (FireValue::Cell(left), FireValue::Cell(right)) => {
            mixed_numeric_error(operator, left, right)
        }
        _ => None,
    }
}

fn value_kind_name(value: &FireValue) -> &'static str {
    match value {
        FireValue::Cell(cell) => match cell {
            FireCell::Nil => "nil",
            FireCell::Bool(_) => "bool",
            FireCell::Reference(_) => "reference",
            other => numeric_kind_name(other).unwrap_or("value"),
        },
        FireValue::Box(boxed) => match boxed {
            FireBox::String(_) => "string",
            FireBox::Object(_) => "object",
            FireBox::Vector(_) => "vector",
            FireBox::Map(_) => "map",
            FireBox::Type(_) => "type",
            FireBox::Module(_) => "module",
            FireBox::Thread(_) => "thread",
            FireBox::Function(_) => "function",
            FireBox::Operation(_) => "operation",
        },
    }
}

/// Error for a built-in binary operator that has no meaning for its operands
/// and no custom operation hook (`FireUnit::register_custom_add`, ...) to
/// handle them.
fn unsupported_binary_operation(
    env: &FireEnv,
    thread: FireHeapPtr,
    operator: &str,
    instruction: FireInstruction,
) -> FireError {
    let (left, right) = match get_binary_operation_values(env, thread, instruction.clone()) {
        Ok(values) => values,
        Err(e) => return e,
    };

    let left_kind = value_kind_name(&left);
    let right_kind = value_kind_name(&right);

    let hint = match operator {
        "+" if left_kind == "string" || right_kind == "string" => "; concatenate strings with '..'",
        ".." => "; '..' concatenates strings, convert other values with 'as string'",
        "&" | "|" => "; '&' and '|' only combine bools (there are no bitwise operators)",
        _ => "",
    };

    FireError::UnsupportedOperation(format!(
        "cannot apply '{}' to {} and {}{}",
        operator, left_kind, right_kind, hint
    ))
}

fn resolve_numeric_cell(env: &FireEnv, cell: &FireCell) -> Result<Option<FireCell>, FireError> {
    match cell {
        FireCell::Int(_)
        | FireCell::Uint(_)
        | FireCell::Byte(_)
        | FireCell::Float32(_)
        | FireCell::Float64(_) => Ok(Some(cell.clone())),

        FireCell::Reference(ptr) => match env.get_heap(*ptr) {
            Some(FireValue::Cell(value)) => match value {
                FireCell::Int(_)
                | FireCell::Uint(_)
                | FireCell::Byte(_)
                | FireCell::Float32(_)
                | FireCell::Float64(_) => Ok(Some(value.clone())),

                _ => Ok(None),
            },

            Some(_) => Ok(None),

            None => Err(FireError::HeapValueNotFound(*ptr)),
        },

        _ => Ok(None),
    }
}

fn execute_binary_numeric_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
    operation: NumericBinaryOperation,
) -> Result<bool, FireError> {
    let (left, right) = match env.get_thread_2_latests_binded_stated_cell_cloned(thread) {
        Ok(cells) => cells,
        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let left_cell = match resolve_numeric_cell(env, left.value()) {
        Ok(Some(cell)) => cell,

        Ok(None) => {
            return Ok(false);
        }

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let right_cell = match resolve_numeric_cell(env, right.value()) {
        Ok(Some(cell)) => cell,

        Ok(None) => {
            return Ok(false);
        }

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    if let Some(error) =
        mixed_numeric_error(numeric_operation_symbol(operation), &left_cell, &right_cell)
    {
        return Err(error);
    }

    if let (NumericBinaryOperation::Power, FireCell::Int(_), FireCell::Int(exponent)) =
        (operation, &left_cell, &right_cell)
    {
        if *exponent < 0 {
            return Err(FireError::NoImplicitConversion(
                "an int raised to a negative exponent is not an int: convert to a float with 'as' (e.g. '(x as f32) ** (n as f32)')"
                    .to_string(),
            ));
        }
    }

    let result = match binary_numeric_cells(&left_cell, &right_cell, operation) {
        Some(result) => result,

        None => {
            return Err(failed_numeric_operation_error(
                &left_cell,
                &right_cell,
                operation,
            ));
        }
    };

    match env.pop_thread_stack_n_times(thread, 2) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, FireBinded::Mutable(result)) {
        Ok(()) => Ok(true),

        Err(e) => Err(e.push(FireError::InvalidInstruction(instruction))),
    }
}

fn execute_custom_binary_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    unit: &FireUnit,
    instruction: FireInstruction,
    instruction_position: FirePosition,
    function: FireNativeFunction,
) -> Result<(), FireError> {
    let (left, right) = match env.get_thread_2_latests_binded_stated_cell_cloned(thread) {
        Ok(cells) => cells,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let args = vec![left.clone(), right.clone()];

    let mut ctx = FireNativeFunctionCallContext::new(env, thread, unit, args);

    let callable = match function.call(&mut ctx) {
        Ok(callable) => callable,

        Err(e) => {
            return Err(e
                .push(FireError::CannotCallValue(
                    "custom binary operation resolution failed".to_string(),
                ))
                .push(FireError::InvalidInstruction(instruction)));
        }
    };

    let callable_ptr = match callable.value() {
        FireCell::Reference(ptr) => *ptr,

        _ => {
            return Err(FireError::CannotCallValue(
                "custom binary operation expected callable".to_string(),
            )
            .push(FireError::InvalidInstruction(instruction)));
        }
    };

    match env.get_heap(callable_ptr) {
        Some(FireValue::Box(FireBox::Function(_))) => {}

        Some(_) => {
            return Err(FireError::CannotCallValue(
                "custom binary operation expected function".to_string(),
            )
            .push(FireError::InvalidInstruction(instruction)));
        }

        None => {
            return Err(FireError::HeapValueNotFound(callable_ptr));
        }
    }

    match env.pop_thread_stack_n_times(thread, 2) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, callable) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, left) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, right) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.execute_function_call(thread, 2, false, Some(instruction_position)) {
        Ok(()) => Ok(()),

        Err(e) => Err(e.push(FireError::InvalidInstruction(instruction))),
    }
}

fn execute_custom_unary_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    unit: &FireUnit,
    instruction: FireInstruction,
    instruction_position: FirePosition,
    function: FireNativeFunction,
) -> Result<(), FireError> {
    let value = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
        Ok(cell) => cell,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let args = vec![value.clone()];

    let mut ctx = FireNativeFunctionCallContext::new(env, thread, unit, args);

    let callable = match function.call(&mut ctx) {
        Ok(callable) => callable,

        Err(e) => {
            return Err(e
                .push(FireError::CannotCallValue(
                    "custom unary operation resolution failed".to_string(),
                ))
                .push(FireError::InvalidInstruction(instruction)));
        }
    };

    let callable_ptr = match callable.value() {
        FireCell::Reference(ptr) => *ptr,

        _ => {
            return Err(FireError::CannotCallValue(
                "custom unary operation expected callable".to_string(),
            )
            .push(FireError::InvalidInstruction(instruction)));
        }
    };

    match env.get_heap(callable_ptr) {
        Some(FireValue::Box(FireBox::Function(_))) => {}

        Some(_) => {
            return Err(FireError::CannotCallValue(
                "custom unary operation expected function".to_string(),
            )
            .push(FireError::InvalidInstruction(instruction)));
        }

        None => {
            return Err(FireError::HeapValueNotFound(callable_ptr));
        }
    }

    match env.pop_thread_stack_n_times(thread, 1) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, callable) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, value) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.execute_function_call(thread, 1, false, Some(instruction_position)) {
        Ok(()) => Ok(()),

        Err(e) => Err(e.push(FireError::InvalidInstruction(instruction))),
    }
}

fn push_thread_operation_result(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
    pops: usize,
    cell: FireCell,
) -> Result<(), FireError> {
    match env.pop_thread_stack_n_times(thread, pops) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, FireBinded::Mutable(cell)) {
        Ok(()) => Ok(()),

        Err(e) => Err(e.push(FireError::InvalidInstruction(instruction))),
    }
}

fn get_binary_operation_values(
    env: &FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
) -> Result<(FireValue, FireValue), FireError> {
    let (left_cell, right_cell) = match env.get_thread_2_latests_binded_stated_cell_cloned(thread) {
        Ok(cells) => cells,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let left = match env.get_value_from_cell(left_cell.value().clone()) {
        Ok(value) => value,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let right = match env.get_value_from_cell(right_cell.value().clone()) {
        Ok(value) => value,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    Ok((left, right))
}

fn execute_unary_negate_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
) -> Result<bool, FireError> {
    let cell = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
        Ok(cell) => cell,
        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let value = match cell.value() {
        FireCell::Int(v) => match v.checked_neg() {
            Some(value) => FireCell::Int(value),
            None => {
                return Err(FireError::NumericOverflow(format!(
                    "arithmetic overflow: the result of -({}) (int) does not fit in int, which holds {}",
                    v,
                    numeric_range_text(cell.value())
                )));
            }
        },
        FireCell::Float32(v) => FireCell::Float32(-v),
        FireCell::Float64(v) => FireCell::Float64(-v),
        _ => {
            return Ok(false);
        }
    };

    match push_thread_operation_result(env, thread, instruction, 1, value) {
        Ok(()) => Ok(true),
        Err(e) => Err(e),
    }
}

fn execute_unary_not_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
) -> Result<bool, FireError> {
    let cell = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
        Ok(cell) => cell,
        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let value = match cell.value() {
        FireCell::Bool(value) => *value,
        _ => {
            return Ok(false);
        }
    };

    match push_thread_operation_result(env, thread, instruction, 1, FireCell::Bool(!value)) {
        Ok(()) => Ok(true),
        Err(e) => Err(e),
    }
}

fn execute_binary_concat_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
) -> Result<bool, FireError> {
    let (left, right) = match get_binary_operation_values(env, thread, instruction.clone()) {
        Ok(values) => values,
        Err(e) => {
            return Err(e);
        }
    };

    let value = match (left, right) {
        (FireValue::Box(FireBox::String(a)), FireValue::Box(FireBox::String(b))) => {
            FireValue::Box(FireBox::String(format!("{}{}", a, b)))
        }

        _ => {
            return Ok(false);
        }
    };

    let cell = match env.get_cell_from_value(value) {
        Ok(cell) => cell,
        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    match push_thread_operation_result(env, thread, instruction, 2, cell) {
        Ok(()) => Ok(true),
        Err(e) => Err(e),
    }
}

fn execute_binary_bool_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
    operation: fn(bool, bool) -> bool,
) -> Result<bool, FireError> {
    let (left_cell, right_cell) = match env.get_thread_2_latests_binded_stated_cell_cloned(thread) {
        Ok(cells) => cells,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let left = match left_cell.value() {
        FireCell::Bool(value) => *value,
        _ => {
            return Ok(false);
        }
    };

    let right = match right_cell.value() {
        FireCell::Bool(value) => *value,
        _ => {
            return Ok(false);
        }
    };

    match push_thread_operation_result(
        env,
        thread,
        instruction,
        2,
        FireCell::Bool(operation(left, right)),
    ) {
        Ok(()) => Ok(true),
        Err(e) => Err(e),
    }
}

fn value_supports_builtin_equals(value: &FireValue) -> bool {
    match value {
        FireValue::Cell(cell) => match cell {
            FireCell::Nil
            | FireCell::Int(_)
            | FireCell::Uint(_)
            | FireCell::Float32(_)
            | FireCell::Float64(_)
            | FireCell::Byte(_)
            | FireCell::Bool(_) => true,

            FireCell::Reference(_) => false,
        },

        FireValue::Box(value) => match value {
            FireBox::String(_) | FireBox::Type(_) => true,

            _ => false,
        },
    }
}

fn execute_binary_equals_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
    invert: bool,
) -> Result<bool, FireError> {
    let (left, right) = match get_binary_operation_values(env, thread, instruction.clone()) {
        Ok(values) => values,
        Err(e) => {
            return Err(e);
        }
    };

    let operator = if invert { "!=" } else { "==" };

    // Any value may be compared with nil: only nil equals nil.
    let left_is_nil = matches!(left, FireValue::Cell(FireCell::Nil));
    let right_is_nil = matches!(right, FireValue::Cell(FireCell::Nil));

    if left_is_nil || right_is_nil {
        let result = (left_is_nil && right_is_nil) != invert;

        return match push_thread_operation_result(
            env,
            thread,
            instruction,
            2,
            FireCell::Bool(result),
        ) {
            Ok(()) => Ok(true),
            Err(e) => Err(e),
        };
    }

    if let Some(error) = mixed_numeric_value_error(operator, &left, &right) {
        return Err(error);
    }

    if !value_supports_builtin_equals(&left) || !value_supports_builtin_equals(&right) {
        return Ok(false);
    }

    let left_kind = value_kind_name(&left);
    let right_kind = value_kind_name(&right);

    if left_kind != right_kind {
        return Err(FireError::UnsupportedOperation(format!(
            "cannot compare {} and {} with '{}': equality needs two values of the same type (only nil compares with anything); convert one side with 'as'",
            left_kind, right_kind, operator
        )));
    }

    let result = if invert {
        !left.equals(&right)
    } else {
        left.equals(&right)
    };

    match push_thread_operation_result(env, thread, instruction, 2, FireCell::Bool(result)) {
        Ok(()) => Ok(true),
        Err(e) => Err(e),
    }
}

fn execute_binary_comparison_operation(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    instruction: FireInstruction,
    operator: &str,
    operation: fn(&FireValue, &FireValue) -> Result<bool, FireError>,
) -> Result<bool, FireError> {
    let (left, right) = match get_binary_operation_values(env, thread, instruction.clone()) {
        Ok(values) => values,
        Err(e) => {
            return Err(e);
        }
    };

    if let Some(error) = mixed_numeric_value_error(operator, &left, &right) {
        return Err(error);
    }

    let result = match operation(&left, &right) {
        Ok(result) => result,

        Err(FireError::InvalidBinaryOperationValue { .. })
        | Err(FireError::InvalidBinaryOperationCell { .. }) => {
            return Ok(false);
        }

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    match push_thread_operation_result(env, thread, instruction, 2, FireCell::Bool(result)) {
        Ok(()) => Ok(true),
        Err(e) => Err(e),
    }
}

/// The cell a local, item or field keeps for a value. A scalar is a plain copy,
/// so it carries no read-only mark (reading `m:x` of a const member gives an
/// ordinary number). A reference keeps its mark: a `var` holding a const
/// container can be reassigned, but the container stays read only through it.
fn local_binding_value(value: FireBindedCell) -> FireBindedCell {
    match value {
        FireBinded::Immutable(FireCell::Reference(ptr)) => {
            FireBinded::Immutable(FireCell::Reference(ptr))
        }
        FireBinded::Immutable(cell) => FireBinded::Mutable(cell),
        mutable => mutable,
    }
}

pub fn execute_instruction(
    instruction: FireInstruction,
    instruction_position: FirePosition,
    constant: Option<FireValue>,
    thread: FireHeapPtr,
    frame_base: usize,
    env: &mut FireEnv,
    unit: &FireUnit,
) -> Result<Option<FireBindedCell>, FireError> {
    match instruction {
        FireInstruction::MakeImmutable => {
            let cell = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(cell) => cell,
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            };

            let immutable = match cell {
                FireBinded::Mutable(value) => FireBinded::Immutable(value),
                FireBinded::Immutable(value) => FireBinded::Immutable(value),
            };

            match env.pop_thread_stack_n_times(thread, 1) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }

            match env.push_thread_binded_stated_cell(thread, immutable) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::PushConst(_) => {
            let constant = match constant {
                Some(value) => value,
                None => return Err(FireError::InstructionExpectedConstant),
            };

            match constant {
                FireValue::Cell(cell) => {
                    match env.push_thread_binded_stated_cell(thread, FireBinded::Mutable(cell)) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                FireValue::Box(value) => {
                    let ptr = env.create_heap_value(FireValue::Box(value));
                    let cell = FireCell::Reference(ptr);

                    match env.push_thread_binded_stated_cell(thread, FireBinded::Mutable(cell)) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }
            }
        }

        FireInstruction::PushLocal(local) => match env.get_thread_local(thread, local).cloned() {
            Ok(cell) => match env.push_thread_binded_stated_cell(thread, cell.clone()) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            },
            Err(e) => {
                return Err(e.push(FireError::InvalidInstruction(instruction)));
            }
        },

        FireInstruction::ReserveLocal(local) => match env.reserve_thread_local(thread, local) {
            Ok(()) => {}
            Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
        },

        FireInstruction::StoreLocal(local) => {
            let stack_len = match env.get_thread_stack_len(thread) {
                Ok(len) => len,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            if stack_len == 0 {
                return Err(FireError::InvalidInstruction(instruction));
            }

            let value_index = stack_len - 1;

            let target_index = match frame_base.checked_add(local) {
                Some(index) => index,
                None => return Err(FireError::InvalidFrame),
            };

            // declaração local: o topo da stack já é o próprio slot
            if value_index == target_index {
                return Ok(None);
            }

            // Whether the slot may be reassigned is decided by its declaration,
            // checked by the generator (a const local is never a StoreLocal
            // target). The cell's own binding only says whether the value it
            // refers to is read only.
            let value = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(value) => local_binding_value(value),
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            match env.set_thread_local(thread, local, value) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }

            match env.pop_thread_stack_n_times(thread, 1) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }
        }

        FireInstruction::BindLocal(local) => {
            let stack_len = match env.get_thread_stack_len(thread) {
                Ok(len) => len,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            match frame_base.checked_add(local) {
                // The top of the stack already is the slot itself.
                Some(index) if index + 1 == stack_len => return Ok(None),
                Some(_) => {}
                None => return Err(FireError::InvalidFrame),
            }

            let value = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(value) => local_binding_value(value),
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            match env.set_thread_local(thread, local, value) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }

            match env.pop_thread_stack_n_times(thread, 1) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }
        }

        FireInstruction::IterStart => {
            let iterable = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(cell) => cell,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            let version = match iterable_heap_value(env, &iterable) {
                Some(FireValue::Box(FireBox::Vector(_))) => 0,
                Some(FireValue::Box(FireBox::Map(map))) => map.version(),
                _ => return Err(not_iterable_error(env, &iterable)),
            };

            match env.push_thread_binded_stated_cell(
                thread,
                FireBinded::Mutable(FireCell::Int(version as isize)),
            ) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }
        }

        FireInstruction::IterNext => {
            let cells = match env.get_thread_latest_n_binded_stated_cells_cloned(thread, 3) {
                Ok(cells) => cells,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            let (version, index) = match (cells[1].value(), cells[2].value()) {
                (FireCell::Int(version), FireCell::Int(index)) => (*version, *index as usize),
                _ => return Err(FireError::InvalidInstruction(instruction)),
            };

            let has_next = match iterable_heap_value(env, &cells[0]) {
                // Re-read every step: a push during the loop extends it.
                Some(FireValue::Box(FireBox::Vector(vector))) => index < vector.len(),
                Some(FireValue::Box(FireBox::Map(map))) => {
                    if map.version() as isize != version {
                        return Err(FireError::InvalidIteration(
                            "the map gained or lost keys during 'for each': insert or remove keys after the loop (changing the value of an existing key is allowed)"
                                .to_string(),
                        ));
                    }

                    index < map.len()
                }
                _ => return Err(not_iterable_error(env, &cells[0])),
            };

            match env.pop_thread_stack_n_times(thread, 3) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }

            match env.push_thread_binded_stated_cell(
                thread,
                FireBinded::Mutable(FireCell::Bool(has_next)),
            ) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }
        }

        FireInstruction::IterKey | FireInstruction::IterValue => {
            let cells = match env.get_thread_latest_n_binded_stated_cells_cloned(thread, 2) {
                Ok(cells) => cells,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            let index = match cells[1].value() {
                FireCell::Int(index) => *index as usize,
                _ => return Err(FireError::InvalidInstruction(instruction)),
            };

            let want_key = matches!(instruction, FireInstruction::IterKey);

            let value = match iterable_heap_value(env, &cells[0]) {
                Some(FireValue::Box(FireBox::Vector(vector))) => {
                    if want_key {
                        FireValue::Cell(FireCell::Int(index as isize))
                    } else {
                        match vector.get(index) {
                            Some(value) => FireValue::Cell(value.value().clone()),
                            None => {
                                return Err(FireError::IndexOutOfBounds {
                                    index,
                                    len: vector.len(),
                                });
                            }
                        }
                    }
                }

                Some(FireValue::Box(FireBox::Map(map))) => match map.entry_at(index) {
                    Some((key, value)) => {
                        if want_key {
                            key.to_value()
                        } else {
                            FireValue::Cell(value.value().clone())
                        }
                    }
                    None => {
                        return Err(FireError::IndexOutOfBounds {
                            index,
                            len: map.len(),
                        });
                    }
                },

                _ => return Err(not_iterable_error(env, &cells[0])),
            };

            // A string key needs its own heap value; every other value is a cell.
            let cell = match env.get_cell_from_value(value) {
                Ok(cell) => cell,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            match env.pop_thread_stack_n_times(thread, 2) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }

            match env.push_thread_binded_stated_cell(thread, FireBinded::Mutable(cell)) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }
        }

        FireInstruction::PushHeap(ptr) => {
            if let Some(name) = env.uninitialized_global_name(ptr) {
                return Err(FireError::UsedBeforeInitialized(format!(
                    "'{}' is used before it is initialized: globals declared with 'var' or 'const' are initialized in the order they appear, after every func, operation, type and mod; move its declaration above the one that uses it",
                    name
                )));
            }

            let value = match env.get_heap(ptr) {
                Some(value) => value.clone(),
                None => return Err(FireError::HeapValueNotFound(ptr)),
            };

            match value {
                FireValue::Cell(cell) => {
                    match env.push_thread_binded_stated_cell(thread, FireBinded::Mutable(cell)) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                FireValue::Box(_) => {
                    match env.push_thread_binded_stated_cell(
                        thread,
                        FireBinded::Mutable(FireCell::Reference(ptr)),
                    ) {
                        Ok(()) => {}
                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }
            }
        }

        FireInstruction::PushHeapRef(ptr) => {
            match env.push_thread_binded_stated_cell(
                thread,
                FireBinded::Mutable(FireCell::Reference(ptr)),
            ) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::StoreHeap => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(value_cell) => {
                    match env.get_thread_latest_binded_stated_cell(thread, 1).cloned() {
                        Ok(ref_cell) => {
                            let ptr: FireHeapPtr = match ref_cell.value() {
                                FireCell::Reference(ptr) => *ptr,
                                _ => return Err(FireError::ExpectedReference),
                            };

                            let value = match env.get_value_from_cell(value_cell.value().clone()) {
                                Ok(value) => value,
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            };

                            match env.pop_thread_stack_n_times(thread, 2) {
                                Ok(()) => match env.assign_heap(ptr, value) {
                                    Ok(()) => {
                                        let names = copied_read_only_values(env, &value_cell);
                                        env.replace_read_only_values(ptr, names);
                                        env.mark_initialized(ptr);
                                    }
                                    Err(e) => {
                                        return Err(
                                            e.push(FireError::InvalidInstruction(instruction))
                                        );
                                    }
                                },
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }
                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::CreateMap(entries) => {
            let cells =
                match env.get_thread_latest_n_binded_stated_cells_cloned(thread, entries * 2) {
                    Ok(cells) => cells,
                    Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
                };

            let mut map = FireMap::new_empty();

            for pair in cells.chunks(2) {
                let key_value = match env.get_value_from_cell(pair[0].value().clone()) {
                    Ok(value) => value,
                    Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
                };

                let key = match FireMapKey::from_value(&key_value) {
                    Ok(key) => key,
                    Err(e) => return Err(e),
                };

                if map.has(&key) {
                    return Err(FireError::DuplicateMapKey(format!(
                        "the key {} appears twice in a map literal",
                        key.describe()
                    )));
                }

                map.insert(key, local_binding_value(pair[1].clone()));
            }

            match env.pop_thread_stack_n_times(thread, entries * 2) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }

            let heap_ptr = env.create_heap_value(FireValue::Box(FireBox::Map(map)));

            match env.push_thread_binded_stated_cell(
                thread,
                FireBinded::Mutable(FireCell::Reference(heap_ptr)),
            ) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }
        }

        FireInstruction::CreateEmptyModule => {
            let heap_ptr =
                env.create_heap_value(FireValue::Box(FireBox::Module(FireModule::new_empty())));

            match env.push_thread_binded_stated_cell(
                thread,
                FireBinded::Mutable(FireCell::Reference(heap_ptr)),
            ) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::CreateVector(size) => {
            match env.get_thread_latest_n_binded_stated_cells_cloned(thread, size) {
                Ok(cells) => match env.pop_thread_stack_n_times(thread, size) {
                    Ok(()) => {
                        let heap_ptr = env.create_heap_value(FireValue::Box(FireBox::Vector(
                            FireVector::new(cells),
                        )));

                        match env.push_thread_binded_stated_cell(
                            thread,
                            FireBinded::Mutable(FireCell::Reference(heap_ptr)),
                        ) {
                            Ok(()) => {}
                            Err(e) => {
                                return Err(e.push(FireError::InvalidInstruction(instruction)));
                            }
                        }
                    }

                    Err(e) => {
                        return Err(e.push(FireError::InvalidInstruction(instruction)));
                    }
                },

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::CreateSuperType(types_count) => {
            match env.get_thread_latest_n_binded_stated_cells_cloned(thread, types_count) {
                Ok(cells) => {
                    let mut custom_types = Vec::new();
                    let mut read_only_values = std::collections::HashSet::new();

                    for cell in cells {
                        match env.get_value_from_cell(cell.value().clone()) {
                            Ok(value) => match value {
                                FireValue::Box(FireBox::Type(FireType::Custom(custom_type))) => {
                                    // The last type that has a field gives it.
                                    let names = copied_read_only_values(env, &cell);
                                    read_only_values
                                        .retain(|name| !custom_type.fields.contains_key(name));
                                    read_only_values.extend(names);
                                    custom_types.push(custom_type);
                                }

                                _ => {
                                    return Err(FireError::InvalidInstruction(instruction));
                                }
                            },

                            Err(e) => {
                                return Err(e.push(FireError::InvalidInstruction(instruction)));
                            }
                        }
                    }

                    match env.pop_thread_stack_n_times(thread, types_count) {
                        Ok(()) => {
                            let heap_ptr = env.create_heap_value(FireValue::Box(FireBox::Type(
                                FireType::Custom(FireCustomType::new_super_type(custom_types)),
                            )));
                            env.replace_read_only_values(heap_ptr, read_only_values);

                            match env.push_thread_binded_stated_cell(
                                thread,
                                FireBinded::Mutable(FireCell::Reference(heap_ptr)),
                            ) {
                                Ok(()) => {}
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::CreateTypedObject => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(cell) => {
                    let read_only_values = copied_read_only_values(env, &cell);
                    let custom_type = match env.get_value_from_cell(cell.value().clone()) {
                        Ok(FireValue::Box(FireBox::Type(FireType::Custom(custom_type)))) => {
                            custom_type
                        }

                        Ok(_) => {
                            return Err(FireError::InvalidInstruction(instruction));
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    };

                    match env.pop_thread_stack_n_times(thread, 1) {
                        Ok(()) => {
                            let heap_ptr = env.create_heap_value(FireValue::Box(FireBox::Object(
                                FireObject::new(custom_type.fields),
                            )));
                            env.replace_read_only_values(heap_ptr, read_only_values);

                            match env.push_thread_binded_stated_cell(
                                thread,
                                FireBinded::Mutable(FireCell::Reference(heap_ptr)),
                            ) {
                                Ok(()) => {}
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::Duplicate => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(cell) => match env.push_thread_binded_stated_cell(thread, cell.clone()) {
                    Ok(()) => {}
                    Err(e) => {
                        return Err(e.push(FireError::InvalidInstruction(instruction)));
                    }
                },

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::Pop => match env.pop_thread_stack_n_times(thread, 1) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidInstruction(instruction)));
            }
        },

        FireInstruction::SetAttribute(name_ptr) | FireInstruction::SetConstAttribute(name_ptr) => {
            let declares_const = matches!(instruction, FireInstruction::SetConstAttribute(_));

            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(value_cell) => match env.get_thread_latest_binded_stated_cell(thread, 1) {
                    Ok(object_cell) => {
                        match ensure_mutable_base(object_cell) {
                            Ok(()) => {}
                            Err(e) => return Err(e),
                        }

                        let object_ptr = match object_cell.value() {
                            FireCell::Reference(ptr) => *ptr,
                            _ => return Err(FireError::ExpectedReference),
                        };

                        let bindedcell = value_cell.clone();

                        match env.get_heap(object_ptr) {
                            Some(FireValue::Box(
                                FireBox::Object(_) | FireBox::Type(FireType::Custom(_)),
                            )) => {
                                match store_field(
                                    env,
                                    object_ptr,
                                    name_ptr,
                                    bindedcell,
                                    declares_const,
                                ) {
                                    Ok(()) => {}
                                    Err(e) => return Err(e),
                                }
                            }

                            Some(FireValue::Box(FireBox::Type(_))) => {
                                return Err(FireError::ExpectedType);
                            }

                            Some(FireValue::Box(FireBox::Map(_))) => {
                                return Err(map_attribute_error(env, name_ptr));
                            }

                            Some(_) => {
                                return Err(FireError::ExpectedObject);
                            }

                            None => {
                                return Err(FireError::HeapValueNotFound(object_ptr));
                            }
                        }

                        match env.pop_thread_stack_n_times(thread, 2) {
                            Ok(()) => {}
                            Err(e) => {
                                return Err(e.push(FireError::InvalidInstruction(instruction)));
                            }
                        }
                    }

                    Err(e) => {
                        return Err(e.push(FireError::InvalidInstruction(instruction)));
                    }
                },

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::InitField(name_ptr) => {
            let value_cell = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(cell) => cell,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            let object_ptr = match env.get_thread_latest_binded_stated_cell(thread, 1) {
                Ok(cell) => match cell.value() {
                    FireCell::Reference(ptr) => *ptr,
                    _ => return Err(FireError::ExpectedReference),
                },
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            let name = env.get_pooled_name(name_ptr).cloned().unwrap_or_default();

            match env.get_heap(object_ptr) {
                Some(FireValue::Box(FireBox::Object(object))) => {
                    if !object.fields.contains_key(&name_ptr) {
                        return Err(FireError::UnknownField(format!(
                            "'{}' is not a field of this type: a construction 'T:{{...}}' can only set the fields that T declares",
                            name
                        )));
                    }

                    match store_field(env, object_ptr, name_ptr, value_cell, false) {
                        Ok(()) => {}
                        Err(e) => return Err(e),
                    }
                }
                Some(_) => return Err(FireError::ExpectedObject),
                None => return Err(FireError::HeapValueNotFound(object_ptr)),
            }

            // Pops the value; the object stays for the next field.
            match env.pop_thread_stack_n_times(thread, 1) {
                Ok(()) => {}
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            }
        }

        FireInstruction::GetAttribute(name_ptr) => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(object_cell) => {
                    let object_ptr = match object_cell.value() {
                        FireCell::Reference(ptr) => *ptr,
                        _ => return Err(FireError::ExpectedReference),
                    };

                    let value = match env.get_heap(object_ptr) {
                        Some(FireValue::Box(FireBox::Object(object))) => {
                            match object.fields.get(&name_ptr) {
                                Some(value) => value.clone(),
                                None => match custom_access_as_cell(env, unit, name_ptr) {
                                    Some(value) => value,
                                    None => return Err(FireError::AttributeNotFound(name_ptr)),
                                },
                            }
                        }

                        Some(FireValue::Box(FireBox::Type(FireType::Custom(custom_type)))) => {
                            match custom_type.fields.get(&name_ptr) {
                                Some(value) => value.clone(),
                                None => match custom_access_as_cell(env, unit, name_ptr) {
                                    Some(value) => value,
                                    None => return Err(FireError::AttributeNotFound(name_ptr)),
                                },
                            }
                        }

                        Some(FireValue::Box(FireBox::Module(module))) => {
                            match module.members.get(&name_ptr) {
                                Some(value) => value.clone(),
                                None => match custom_access_as_cell(env, unit, name_ptr) {
                                    Some(value) => value,
                                    None => return Err(FireError::AttributeNotFound(name_ptr)),
                                },
                            }
                        }

                        Some(FireValue::Box(FireBox::Map(_))) => {
                            match map_attribute_as_cell(env, unit, name_ptr) {
                                Ok(value) => value,
                                Err(e) => return Err(e),
                            }
                        }

                        // A reference to a map behaves as the map, as in `m[key]`.
                        Some(FireValue::Cell(FireCell::Reference(_)))
                            if matches!(
                                iterable_heap_value(env, &object_cell),
                                Some(FireValue::Box(FireBox::Map(_)))
                            ) =>
                        {
                            match map_attribute_as_cell(env, unit, name_ptr) {
                                Ok(value) => value,
                                Err(e) => return Err(e),
                            }
                        }

                        Some(_) => match custom_access_as_cell(env, unit, name_ptr) {
                            Some(value) => value,
                            None => return Err(FireError::AttributeNotFound(name_ptr)),
                        },

                        None => return Err(FireError::HeapValueNotFound(object_ptr)),
                    };

                    match env.pop_thread_stack_n_times(thread, 1) {
                        Ok(()) => {
                            let value = inherit_binding_from_base(&object_cell, value);

                            match env.push_thread_binded_stated_cell(thread, value) {
                                Ok(()) => {}
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::SetMember(name_ptr) | FireInstruction::SetConstMember(name_ptr) => {
            let declares_const = matches!(instruction, FireInstruction::SetConstMember(_));

            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(value_cell) => match env.get_thread_latest_binded_stated_cell(thread, 1) {
                    Ok(module_cell) => {
                        match ensure_mutable_base(module_cell) {
                            Ok(()) => {}
                            Err(e) => return Err(e),
                        }
                        let module_ptr = match module_cell.value() {
                            FireCell::Reference(ptr) => *ptr,
                            _ => return Err(FireError::ExpectedReference),
                        };

                        let value = value_cell.clone();

                        match env.get_heap(module_ptr) {
                            Some(FireValue::Box(FireBox::Module(_))) => {
                                match store_field(env, module_ptr, name_ptr, value, declares_const)
                                {
                                    Ok(()) => {}
                                    Err(e) => return Err(e),
                                }
                            }

                            Some(_) => {
                                return Err(FireError::ExpectedModule);
                            }

                            None => {
                                return Err(FireError::HeapValueNotFound(module_ptr));
                            }
                        }

                        match env.pop_thread_stack_n_times(thread, 2) {
                            Ok(()) => {}
                            Err(e) => {
                                return Err(e.push(FireError::InvalidInstruction(instruction)));
                            }
                        }
                    }

                    Err(e) => {
                        return Err(e.push(FireError::InvalidInstruction(instruction)));
                    }
                },

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::GetMember(name_ptr) => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(module_cell) => {
                    let module_ptr = match module_cell.value() {
                        FireCell::Reference(ptr) => *ptr,
                        _ => return Err(FireError::ExpectedReference),
                    };

                    let value = match env.get_heap(module_ptr) {
                        Some(FireValue::Box(FireBox::Module(module))) => {
                            match module.members.get(&name_ptr) {
                                Some(value) => value.clone(),
                                None => {
                                    return Err(FireError::AttributeNotFound(name_ptr));
                                }
                            }
                        }

                        Some(_) => {
                            return Err(FireError::ExpectedModule);
                        }

                        None => {
                            return Err(FireError::HeapValueNotFound(module_ptr));
                        }
                    };

                    match env.pop_thread_stack_n_times(thread, 1) {
                        Ok(()) => {
                            let value = inherit_binding_from_base(&module_cell, value);

                            match env.push_thread_binded_stated_cell(thread, value) {
                                Ok(()) => {}
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::Jump(target) => match env.set_thread_program_counter(thread, target) {
            Ok(()) => {}
            Err(e) => {
                return Err(e.push(FireError::InvalidInstruction(instruction)));
            }
        },

        FireInstruction::JumpIfTrue(address) => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(condition_cell) => {
                    let condition = match condition_cell.value() {
                        FireCell::Bool(value) => *value,
                        _ => {
                            return Err(FireError::InvalidInstruction(instruction));
                        }
                    };

                    match env.pop_thread_stack_n_times(thread, 1) {
                        Ok(()) => {
                            if condition {
                                match env.set_thread_program_counter(thread, address) {
                                    Ok(()) => {}
                                    Err(e) => {
                                        return Err(
                                            e.push(FireError::InvalidInstruction(instruction))
                                        );
                                    }
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::JumpIfFalse(address) => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(condition_cell) => {
                    let condition = match condition_cell.value() {
                        FireCell::Bool(value) => *value,
                        _ => {
                            return Err(FireError::InvalidInstruction(instruction));
                        }
                    };

                    match env.pop_thread_stack_n_times(thread, 1) {
                        Ok(()) => {
                            if !condition {
                                match env.set_thread_program_counter(thread, address) {
                                    Ok(()) => {}
                                    Err(e) => {
                                        return Err(
                                            e.push(FireError::InvalidInstruction(instruction))
                                        );
                                    }
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::Return => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(value) => {
                    return Ok(Some(value));
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }
        FireInstruction::FunctionCall(args_count) => {
            match execute_callable_call(
                env,
                thread,
                unit,
                args_count,
                false,
                Some(instruction_position.clone()),
                instruction.clone(),
            ) {
                Ok(()) => return Ok(None),

                Err(e) => {
                    return Err(e);
                }
            }
        }
        FireInstruction::PushString(name_ptr) => {
            let heap_ptr = env.create_heap_value(FireValue::Box(FireBox::String(
                match env.get_pooled_name(name_ptr) {
                    Some(name) => name.clone(),
                    None => {
                        return Err(FireError::NameNotFound(name_ptr));
                    }
                },
            )));

            match env.push_thread_binded_stated_cell(
                thread,
                FireBinded::Mutable(FireCell::Reference(heap_ptr)),
            ) {
                Ok(()) => {}
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::Convert => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(target_cell) => {
                    match env.get_thread_latest_binded_stated_cell(thread, 1).cloned() {
                        Ok(value_cell) => {
                            let target_value = match target_cell.value() {
                                cell => match env.get_value_from_cell(cell.clone()) {
                                    Ok(value) => value,
                                    Err(e) => {
                                        return Err(
                                            e.push(FireError::InvalidInstruction(instruction))
                                        );
                                    }
                                },
                            };

                            // `as vec` / `as map` only check the kind and keep the
                            // very same value (same reference, same binding).
                            let container = match &target_value {
                                FireValue::Box(FireBox::Type(FireType::Vector)) => {
                                    Some(FireType::Vector)
                                }
                                FireValue::Box(FireBox::Type(FireType::Map)) => Some(FireType::Map),
                                _ => None,
                            };

                            if let Some(target_type) = container {
                                let matches =
                                    match (&target_type, iterable_heap_value(env, &value_cell)) {
                                        (
                                            FireType::Vector,
                                            Some(FireValue::Box(FireBox::Vector(_))),
                                        ) => true,
                                        (FireType::Map, Some(FireValue::Box(FireBox::Map(_)))) => {
                                            true
                                        }
                                        _ => false,
                                    };

                                if !matches {
                                    let from =
                                        match env.get_value_from_cell(value_cell.value().clone()) {
                                            Ok(value) => value,
                                            Err(e) => return Err(e),
                                        };

                                    return Err(FireError::InvalidConversion {
                                        from,
                                        to: target_type,
                                    });
                                }

                                if let Err(e) = env.pop_thread_stack_n_times(thread, 2) {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }

                                if let Err(e) =
                                    env.push_thread_binded_stated_cell(thread, value_cell.clone())
                                {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }

                                return Ok(None);
                            }

                            let value = match value_cell.value() {
                                cell => match env.get_value_from_cell(cell.clone()) {
                                    Ok(value) => value,
                                    Err(e) => {
                                        return Err(
                                            e.push(FireError::InvalidInstruction(instruction))
                                        );
                                    }
                                },
                            };

                            let target_type = match target_value {
                                FireValue::Box(FireBox::Type(value)) => value,
                                _ => return Err(FireError::ExpectedType),
                            };

                            let converted = match value.convert(target_type) {
                                Ok(value) => value,
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            };

                            let cell = match env.get_cell_from_value(converted) {
                                Ok(cell) => cell,
                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            };

                            if let FireCell::Reference(ptr) = &cell {
                                let names = copied_read_only_values(env, &value_cell);
                                env.replace_read_only_values(*ptr, names);
                            }

                            match env.pop_thread_stack_n_times(thread, 2) {
                                Ok(()) => {
                                    match env.push_thread_binded_stated_cell(
                                        thread,
                                        FireBinded::Mutable(cell),
                                    ) {
                                        Ok(()) => {}
                                        Err(e) => {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }
                                    }
                                }

                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::Add => match execute_binary_numeric_operation(
            env,
            thread,
            instruction.clone(),
            NumericBinaryOperation::Add,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_add() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "+", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {
                        return Ok(None);
                    }

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },
        FireInstruction::Subtract => match execute_binary_numeric_operation(
            env,
            thread,
            instruction.clone(),
            NumericBinaryOperation::Subtract,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_subtract() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "-", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {
                        return Ok(None);
                    }

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },
        FireInstruction::Multiply => match execute_binary_numeric_operation(
            env,
            thread,
            instruction.clone(),
            NumericBinaryOperation::Multiply,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_multiply() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "*", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::Divide => match execute_binary_numeric_operation(
            env,
            thread,
            instruction.clone(),
            NumericBinaryOperation::Divide,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_divide() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "/", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::Power => match execute_binary_numeric_operation(
            env,
            thread,
            instruction.clone(),
            NumericBinaryOperation::Power,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_power() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "**", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::Remainder => match execute_binary_numeric_operation(
            env,
            thread,
            instruction.clone(),
            NumericBinaryOperation::Remainder,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_remainder() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "%", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::Negate => {
            match execute_unary_negate_operation(env, thread, instruction.clone()) {
                Ok(true) => {}

                Ok(false) => {
                    let custom = match unit.custom_negate() {
                        Some(custom) => custom.clone(),

                        None => {
                            return Err(unsupported_unary_operation(env, thread, "-", instruction));
                        }
                    };

                    match execute_custom_unary_operation(
                        env,
                        thread,
                        unit,
                        instruction,
                        instruction_position.clone(),
                        custom,
                    ) {
                        Ok(()) => {}

                        Err(e) => {
                            return Err(e);
                        }
                    }
                }

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::Concat => {
            match execute_binary_concat_operation(env, thread, instruction.clone()) {
                Ok(true) => {}

                Ok(false) => {
                    let custom = match unit.custom_concat() {
                        Some(custom) => custom.clone(),

                        None => {
                            return Err(unsupported_binary_operation(
                                env,
                                thread,
                                "..",
                                instruction,
                            ));
                        }
                    };

                    match execute_custom_binary_operation(
                        env,
                        thread,
                        unit,
                        instruction,
                        instruction_position.clone(),
                        custom,
                    ) {
                        Ok(()) => {}

                        Err(e) => {
                            return Err(e);
                        }
                    }
                }

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::And => {
            match execute_binary_bool_operation(env, thread, instruction.clone(), |left, right| {
                left && right
            }) {
                Ok(true) => {}

                Ok(false) => {
                    let custom = match unit.custom_and() {
                        Some(custom) => custom.clone(),

                        None => {
                            return Err(unsupported_binary_operation(
                                env,
                                thread,
                                "&",
                                instruction,
                            ));
                        }
                    };

                    match execute_custom_binary_operation(
                        env,
                        thread,
                        unit,
                        instruction,
                        instruction_position.clone(),
                        custom,
                    ) {
                        Ok(()) => {}

                        Err(e) => {
                            return Err(e);
                        }
                    }
                }

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::Or => {
            match execute_binary_bool_operation(env, thread, instruction.clone(), |left, right| {
                left || right
            }) {
                Ok(true) => {}

                Ok(false) => {
                    let custom = match unit.custom_or() {
                        Some(custom) => custom.clone(),

                        None => {
                            return Err(unsupported_binary_operation(
                                env,
                                thread,
                                "|",
                                instruction,
                            ));
                        }
                    };

                    match execute_custom_binary_operation(
                        env,
                        thread,
                        unit,
                        instruction,
                        instruction_position.clone(),
                        custom,
                    ) {
                        Ok(()) => {}

                        Err(e) => {
                            return Err(e);
                        }
                    }
                }

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::Not => match execute_unary_not_operation(env, thread, instruction.clone())
        {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_not() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_unary_operation(env, thread, "!", instruction));
                    }
                };

                match execute_custom_unary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::Equals => {
            match execute_binary_equals_operation(env, thread, instruction.clone(), false) {
                Ok(true) => {}

                Ok(false) => {
                    let custom = match unit.custom_equals() {
                        Some(custom) => custom.clone(),

                        None => {
                            return Err(unsupported_binary_operation(
                                env,
                                thread,
                                "==",
                                instruction,
                            ));
                        }
                    };

                    match execute_custom_binary_operation(
                        env,
                        thread,
                        unit,
                        instruction,
                        instruction_position.clone(),
                        custom,
                    ) {
                        Ok(()) => {}

                        Err(e) => {
                            return Err(e);
                        }
                    }
                }

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::NotEquals => {
            match execute_binary_equals_operation(env, thread, instruction.clone(), true) {
                Ok(true) => {}

                Ok(false) => {
                    let custom = match unit.custom_not_equals() {
                        Some(custom) => custom.clone(),

                        None => {
                            return Err(unsupported_binary_operation(
                                env,
                                thread,
                                "!=",
                                instruction,
                            ));
                        }
                    };

                    match execute_custom_binary_operation(
                        env,
                        thread,
                        unit,
                        instruction,
                        instruction_position.clone(),
                        custom,
                    ) {
                        Ok(()) => {}

                        Err(e) => {
                            return Err(e);
                        }
                    }
                }

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::TryFunctionCall(args_count) => {
            match execute_callable_call(
                env,
                thread,
                unit,
                args_count,
                true,
                Some(instruction_position.clone()),
                instruction.clone(),
            ) {
                Ok(()) => return Ok(None),

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::GreaterThan => match execute_binary_comparison_operation(
            env,
            thread,
            instruction.clone(),
            ">",
            FireValue::greater_than,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_greater_than() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, ">", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::GreaterEqualsThan => match execute_binary_comparison_operation(
            env,
            thread,
            instruction.clone(),
            ">=",
            FireValue::greater_equals_than,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_greater_equals_than() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, ">=", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::LessThan => match execute_binary_comparison_operation(
            env,
            thread,
            instruction.clone(),
            "<",
            FireValue::less_than,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_less_than() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "<", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::LessEqualsThan => match execute_binary_comparison_operation(
            env,
            thread,
            instruction.clone(),
            "<=",
            FireValue::less_equals_than,
        ) {
            Ok(true) => {}

            Ok(false) => {
                let custom = match unit.custom_less_equals_than() {
                    Some(custom) => custom.clone(),

                    None => {
                        return Err(unsupported_binary_operation(env, thread, "<=", instruction));
                    }
                };

                match execute_custom_binary_operation(
                    env,
                    thread,
                    unit,
                    instruction,
                    instruction_position.clone(),
                    custom,
                ) {
                    Ok(()) => {}

                    Err(e) => {
                        return Err(e);
                    }
                }
            }

            Err(e) => {
                return Err(e);
            }
        },

        FireInstruction::OperationCall => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(right_cell) => {
                    match env.get_thread_latest_binded_stated_cell(thread, 1).cloned() {
                        Ok(left_cell) => {
                            match env.get_thread_latest_binded_stated_cell(thread, 2).cloned() {
                                Ok(operation_cell) => {
                                    let operation_ptr = match operation_cell.value() {
                                        FireCell::Reference(ptr) => *ptr,
                                        _ => {
                                            return Err(FireError::ExpectedReference);
                                        }
                                    };

                                    match env.get_heap(operation_ptr) {
                                        Some(FireValue::Box(FireBox::Operation(_))) => {}

                                        Some(FireValue::Box(FireBox::Function(_))) => {
                                            return Err(FireError::ExpectedOperation);
                                        }

                                        Some(_) => {
                                            return Err(FireError::ExpectedOperation);
                                        }

                                        None => {
                                            return Err(FireError::HeapValueNotFound(
                                                operation_ptr,
                                            ));
                                        }
                                    }

                                    match env.pop_thread_stack_n_times(thread, 3) {
                                        Ok(()) => {
                                            match env.get_thread_stack_len(thread) {
                                                Ok(base) => {
                                                    match env.push_thread_binded_stated_cell(
                                                        thread, left_cell,
                                                    ) {
                                                        Ok(()) => {
                                                            match env
                                                                .push_thread_binded_stated_cell(
                                                                    thread, right_cell,
                                                                ) {
                                                                Ok(()) => {
                                                                    match env.push_thread_frame(
                                                                        thread,
                                                                        FireFrame::new(
                                                                            operation_ptr,
                                                                            base,
                                                                            2,
                                                                        ),
                                                                    ) {
                                                                        Ok(()) => return Ok(None),
                                                                        Err(e) => {
                                                                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                                                                        }
                                                                    }
                                                                }

                                                                Err(e) => {
                                                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                                                }
                                                            }
                                                        }

                                                        Err(e) => {
                                                            return Err(e.push(
                                                                FireError::InvalidInstruction(
                                                                    instruction,
                                                                ),
                                                            ));
                                                        }
                                                    }
                                                }

                                                Err(e) => {
                                                    return Err(e.push(
                                                        FireError::InvalidInstruction(instruction),
                                                    ));
                                                }
                                            }
                                        }

                                        Err(e) => {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }
                                    }
                                }

                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::GetIndex => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(index_cell) => {
                    match env.get_thread_latest_binded_stated_cell(thread, 1).cloned() {
                        Ok(object_cell) => {
                            let index_value = match index_cell.value() {
                                cell => match env.get_value_from_cell(cell.clone()) {
                                    Ok(value) => value,
                                    Err(e) => {
                                        return Err(
                                            e.push(FireError::InvalidInstruction(instruction))
                                        );
                                    }
                                },
                            };

                            let vector_index = match &index_value {
                                FireValue::Cell(FireCell::Int(v)) => {
                                    if *v < 0 {
                                        return Err(FireError::InvalidIndexTypeValue(
                                            index_value.clone(),
                                        ));
                                    }

                                    Some(*v as usize)
                                }

                                FireValue::Cell(FireCell::Uint(v)) => Some(*v),

                                _ => None,
                            };

                            let object_key = match &index_value {
                                FireValue::Box(FireBox::String(key)) => {
                                    Some(env.ensure_pooled_name_ptr(key.clone()))
                                }

                                _ => None,
                            };

                            let object_value = match object_cell.value() {
                                FireCell::Reference(start_ptr) => {
                                    let mut ptr = *start_ptr;

                                    loop {
                                        match env.get_heap(ptr) {
                                            Some(FireValue::Cell(FireCell::Reference(next))) => {
                                                ptr = *next;
                                            }
                                            Some(_) => break,
                                            None => {
                                                return Err(FireError::HeapValueNotFound(ptr));
                                            }
                                        }
                                    }

                                    if let (
                                        Some(index),
                                        Some(FireValue::Box(FireBox::Vector(vector))),
                                    ) = (vector_index, env.get_heap(ptr))
                                    {
                                        let value = match vector.values.get(index) {
                                            Some(value) => value.clone(),
                                            None => {
                                                return Err(FireError::IndexOutOfBounds {
                                                    index,
                                                    len: vector.values.len(),
                                                });
                                            }
                                        };

                                        // Fast path: same tail as the general case below.
                                        if let Err(e) = env.pop_thread_stack_n_times(thread, 2) {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }

                                        let value = inherit_binding_from_base(&object_cell, value);

                                        if let Err(e) =
                                            env.push_thread_binded_stated_cell(thread, value)
                                        {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }

                                        return Ok(None);
                                    }

                                    if let Some(FireValue::Box(FireBox::Map(map))) =
                                        env.get_heap(ptr)
                                    {
                                        let key = match FireMapKey::from_value(&index_value) {
                                            Ok(key) => key,
                                            Err(e) => return Err(e),
                                        };

                                        let value = match map.get(&key) {
                                            Some(value) => value.clone(),
                                            None => {
                                                return Err(FireError::KeyNotFound(format!(
                                                    "the map has no key {}: check with 'm.has(key)' before reading",
                                                    key.describe()
                                                )));
                                            }
                                        };

                                        if let Err(e) = env.pop_thread_stack_n_times(thread, 2) {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }

                                        let value = inherit_binding_from_base(&object_cell, value);

                                        if let Err(e) =
                                            env.push_thread_binded_stated_cell(thread, value)
                                        {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }

                                        return Ok(None);
                                    }

                                    match env.get_heap(ptr) {
                                        Some(value) => value.clone(),
                                        None => {
                                            return Err(FireError::HeapValueNotFound(ptr));
                                        }
                                    }
                                }

                                value => FireValue::Cell(value.clone()),
                            };

                            let value = match object_value {
                                FireValue::Box(FireBox::Vector(vector)) => {
                                    if let Some(name_ptr) = object_key {
                                        match custom_access_as_cell(env, unit, name_ptr) {
                                            Some(value) => value,
                                            None => {
                                                return Err(FireError::AttributeNotFound(name_ptr));
                                            }
                                        }
                                    } else {
                                        let index = match vector_index {
                                            Some(index) => index,
                                            None => {
                                                return Err(FireError::InvalidIndexTypeValue(
                                                    index_value,
                                                ));
                                            }
                                        };

                                        match vector.values.get(index) {
                                            Some(value) => value.clone(),
                                            None => {
                                                return Err(FireError::IndexOutOfBounds {
                                                    index,
                                                    len: vector.values.len(),
                                                });
                                            }
                                        }
                                    }
                                }

                                FireValue::Box(FireBox::String(text)) => {
                                    if let Some(name_ptr) = object_key {
                                        match custom_access_as_cell(env, unit, name_ptr) {
                                            Some(value) => value,
                                            None => {
                                                return Err(FireError::AttributeNotFound(name_ptr));
                                            }
                                        }
                                    } else {
                                        let index = match vector_index {
                                            Some(index) => index,
                                            None => {
                                                return Err(FireError::InvalidIndexTypeValue(
                                                    index_value,
                                                ));
                                            }
                                        };

                                        let ch = match text.chars().nth(index) {
                                            Some(ch) => ch,
                                            None => {
                                                return Err(FireError::IndexOutOfBounds {
                                                    index,
                                                    len: text.chars().count(),
                                                });
                                            }
                                        };

                                        let ptr = env.create_heap_value(FireValue::Box(
                                            FireBox::String(ch.to_string()),
                                        ));

                                        FireBinded::Mutable(FireCell::Reference(ptr))
                                    }
                                }

                                FireValue::Box(FireBox::Object(_)) => {
                                    return Err(object_index_error());
                                }

                                FireValue::Box(FireBox::Type(FireType::Custom(custom_type))) => {
                                    let name_ptr = match object_key {
                                        Some(name_ptr) => name_ptr,
                                        None => {
                                            return Err(FireError::InvalidIndexTypeValue(
                                                index_value,
                                            ));
                                        }
                                    };

                                    match custom_type.fields.get(&name_ptr) {
                                        Some(value) => value.clone(),
                                        None => match custom_access_as_cell(env, unit, name_ptr) {
                                            Some(value) => value,
                                            None => {
                                                return Err(FireError::AttributeNotFound(name_ptr));
                                            }
                                        },
                                    }
                                }

                                FireValue::Box(FireBox::Module(module)) => {
                                    let name_ptr = match object_key {
                                        Some(name_ptr) => name_ptr,
                                        None => {
                                            return Err(FireError::InvalidIndexTypeValue(
                                                index_value,
                                            ));
                                        }
                                    };

                                    match module.members.get(&name_ptr) {
                                        Some(value) => value.clone(),
                                        None => match custom_access_as_cell(env, unit, name_ptr) {
                                            Some(value) => value,
                                            None => {
                                                return Err(FireError::AttributeNotFound(name_ptr));
                                            }
                                        },
                                    }
                                }

                                _ => {
                                    let name_ptr = match object_key {
                                        Some(name_ptr) => name_ptr,
                                        None => {
                                            return Err(FireError::CannotIndexValue(
                                                "non-indexable value".to_string(),
                                            ));
                                        }
                                    };

                                    match custom_access_as_cell(env, unit, name_ptr) {
                                        Some(value) => value,
                                        None => {
                                            return Err(FireError::AttributeNotFound(name_ptr));
                                        }
                                    }
                                }
                            };

                            match env.pop_thread_stack_n_times(thread, 2) {
                                Ok(()) => {
                                    let value = inherit_binding_from_base(&object_cell, value);

                                    match env.push_thread_binded_stated_cell(thread, value) {
                                        Ok(()) => {}
                                        Err(e) => {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }
                                    }
                                }

                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::SetIndex => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(value_cell) => {
                    match env.get_thread_latest_binded_stated_cell(thread, 1).cloned() {
                        Ok(index_cell) => {
                            match env.get_thread_latest_binded_stated_cell(thread, 2).cloned() {
                                Ok(object_cell) => {
                                    match ensure_mutable_base(&object_cell) {
                                        Ok(()) => {}
                                        Err(e) => return Err(e),
                                    }

                                    let index_value = match index_cell.value() {
                                        cell => match env.get_value_from_cell(cell.clone()) {
                                            Ok(value) => value,
                                            Err(e) => {
                                                return Err(e.push(FireError::InvalidInstruction(
                                                    instruction,
                                                )));
                                            }
                                        },
                                    };

                                    let mut object_ptr = match object_cell.value() {
                                        FireCell::Reference(ptr) => *ptr,
                                        _ => {
                                            return Err(FireError::ExpectedReference);
                                        }
                                    };

                                    loop {
                                        let next_ptr = match env.get_heap(object_ptr) {
                                            Some(FireValue::Cell(FireCell::Reference(ptr))) => {
                                                Some(*ptr)
                                            }
                                            Some(_) => None,
                                            None => {
                                                return Err(FireError::HeapValueNotFound(
                                                    object_ptr,
                                                ));
                                            }
                                        };

                                        match next_ptr {
                                            Some(ptr) => object_ptr = ptr,
                                            None => break,
                                        }
                                    }

                                    let string_replacement = match env.get_heap(object_ptr) {
                                        Some(FireValue::Box(FireBox::String(_))) => {
                                            match env
                                                .get_value_from_cell(value_cell.value().clone())
                                            {
                                                Ok(FireValue::Box(FireBox::String(value))) => {
                                                    if value.chars().count() != 1 {
                                                        return Err(FireError::InvalidInstruction(
                                                            instruction,
                                                        ));
                                                    }

                                                    match value.chars().next() {
                                                        Some(ch) => Some(ch),
                                                        None => {
                                                            return Err(
                                                                FireError::InvalidInstruction(
                                                                    instruction,
                                                                ),
                                                            );
                                                        }
                                                    }
                                                }

                                                Ok(_) => {
                                                    return Err(FireError::InvalidInstruction(
                                                        instruction,
                                                    ));
                                                }

                                                Err(e) => {
                                                    return Err(e.push(
                                                        FireError::InvalidInstruction(instruction),
                                                    ));
                                                }
                                            }
                                        }

                                        Some(_) => None,
                                        None => {
                                            return Err(FireError::HeapValueNotFound(object_ptr));
                                        }
                                    };

                                    let vector_index = match &index_value {
                                        FireValue::Cell(FireCell::Int(v)) => {
                                            if *v < 0 {
                                                return Err(FireError::InvalidIndexTypeValue(
                                                    index_value.clone(),
                                                ));
                                            }

                                            Some(*v as usize)
                                        }

                                        FireValue::Cell(FireCell::Uint(v)) => Some(*v),

                                        _ => None,
                                    };

                                    let object_key = match &index_value {
                                        FireValue::Box(FireBox::String(key)) => {
                                            Some(env.ensure_pooled_name_ptr(key.clone()))
                                        }

                                        _ => None,
                                    };

                                    match env.get_heap_mut(object_ptr) {
                                        Some(FireValue::Box(FireBox::Vector(vector))) => {
                                            let index = match vector_index {
                                                Some(index) => index,
                                                None => {
                                                    return Err(FireError::InvalidIndexTypeValue(
                                                        index_value,
                                                    ));
                                                }
                                            };

                                            if index >= vector.values.len() {
                                                return Err(FireError::IndexOutOfBounds {
                                                    index,
                                                    len: vector.values.len(),
                                                });
                                            }

                                            vector.values[index] = local_binding_value(value_cell);
                                        }

                                        Some(FireValue::Box(FireBox::String(value))) => {
                                            let index = match vector_index {
                                                Some(index) => index,
                                                None => {
                                                    return Err(FireError::InvalidIndexTypeValue(
                                                        index_value,
                                                    ));
                                                }
                                            };

                                            let mut chars: Vec<char> = value.chars().collect();

                                            if index >= chars.len() {
                                                return Err(FireError::IndexOutOfBounds {
                                                    index,
                                                    len: chars.len(),
                                                });
                                            }

                                            let replacement_char = match string_replacement {
                                                Some(ch) => ch,
                                                None => {
                                                    return Err(FireError::InvalidInstruction(
                                                        instruction,
                                                    ));
                                                }
                                            };

                                            chars[index] = replacement_char;
                                            *value = chars.into_iter().collect();
                                        }

                                        Some(FireValue::Box(FireBox::Map(map))) => {
                                            let key = match FireMapKey::from_value(&index_value) {
                                                Ok(key) => key,
                                                Err(e) => return Err(e),
                                            };

                                            map.insert(key, local_binding_value(value_cell));
                                        }

                                        Some(FireValue::Box(FireBox::Object(_))) => {
                                            return Err(object_index_error());
                                        }

                                        Some(FireValue::Box(FireBox::Type(FireType::Custom(
                                            _,
                                        )))) => {
                                            let name_ptr = match object_key {
                                                Some(name_ptr) => name_ptr,
                                                None => {
                                                    return Err(FireError::InvalidIndexTypeValue(
                                                        index_value,
                                                    ));
                                                }
                                            };

                                            match store_field(
                                                env, object_ptr, name_ptr, value_cell, false,
                                            ) {
                                                Ok(()) => {}
                                                Err(e) => return Err(e),
                                            }
                                        }

                                        Some(FireValue::Box(FireBox::Module(_))) => {
                                            let name_ptr = match object_key {
                                                Some(name_ptr) => name_ptr,
                                                None => {
                                                    return Err(FireError::InvalidIndexTypeValue(
                                                        index_value,
                                                    ));
                                                }
                                            };

                                            match store_field(
                                                env, object_ptr, name_ptr, value_cell, false,
                                            ) {
                                                Ok(()) => {}
                                                Err(e) => return Err(e),
                                            }
                                        }

                                        Some(FireValue::Box(FireBox::Type(_))) => {
                                            return Err(FireError::ExpectedType);
                                        }

                                        Some(_) => {
                                            return Err(FireError::CannotSetIndex(
                                                "non-indexable heap value".to_string(),
                                            ));
                                        }

                                        None => {
                                            return Err(FireError::HeapValueNotFound(object_ptr));
                                        }
                                    }

                                    match env.pop_thread_stack_n_times(thread, 3) {
                                        Ok(()) => {}
                                        Err(e) => {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }
                                    }
                                }

                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::FunctionCallSpread(fixed_args_count) => {
            let args_count = match spread_last_argument(env, thread, fixed_args_count, &instruction)
            {
                Ok(count) => count,
                Err(e) => return Err(e),
            };

            match execute_instruction(
                FireInstruction::FunctionCall(args_count),
                instruction_position.clone(),
                None,
                thread,
                frame_base,
                env,
                unit,
            ) {
                Ok(value) => return Ok(value),
                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }

        FireInstruction::TryFunctionCallSpread(fixed_args_count) => {
            let args_count = match spread_last_argument(env, thread, fixed_args_count, &instruction)
            {
                Ok(count) => count,
                Err(e) => return Err(e),
            };

            match execute_callable_call(
                env,
                thread,
                unit,
                args_count,
                true,
                Some(instruction_position.clone()),
                instruction.clone(),
            ) {
                Ok(()) => return Ok(None),

                Err(e) => {
                    return Err(e);
                }
            }
        }

        FireInstruction::TryOperationCall => {
            match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(right_cell) => {
                    match env.get_thread_latest_binded_stated_cell(thread, 1).cloned() {
                        Ok(left_cell) => {
                            match env.get_thread_latest_binded_stated_cell(thread, 2).cloned() {
                                Ok(operation_cell) => {
                                    let operation_ptr = match operation_cell.value() {
                                        FireCell::Reference(ptr) => *ptr,

                                        _ => {
                                            return Err(FireError::ExpectedReference);
                                        }
                                    };

                                    match env.get_heap(operation_ptr) {
                                        Some(FireValue::Box(FireBox::Operation(_))) => {}

                                        Some(_) => {
                                            return Err(FireError::ExpectedOperation);
                                        }

                                        None => {
                                            return Err(FireError::HeapValueNotFound(
                                                operation_ptr,
                                            ));
                                        }
                                    }

                                    match env.pop_thread_stack_n_times(thread, 3) {
                                        Ok(()) => match env.get_thread_stack_len(thread) {
                                            Ok(base) => {
                                                match env.push_thread_binded_stated_cell(
                                                    thread, left_cell,
                                                ) {
                                                    Ok(()) => {
                                                        match env.push_thread_binded_stated_cell(
                                                            thread, right_cell,
                                                        ) {
                                                            Ok(()) => {
                                                                match env.push_thread_frame(
                                                                    thread,
                                                                    FireFrame::new_try(
                                                                        operation_ptr,
                                                                        base,
                                                                        2,
                                                                    ),
                                                                ) {
                                                                    Ok(()) => return Ok(None),

                                                                    Err(e) => {
                                                                        return Err(e.push(
                                                                        FireError::InvalidInstruction(
                                                                            instruction,
                                                                        ),
                                                                    ));
                                                                    }
                                                                }
                                                            }

                                                            Err(e) => {
                                                                return Err(e.push(
                                                                    FireError::InvalidInstruction(
                                                                        instruction,
                                                                    ),
                                                                ));
                                                            }
                                                        }
                                                    }

                                                    Err(e) => {
                                                        return Err(e.push(
                                                            FireError::InvalidInstruction(
                                                                instruction,
                                                            ),
                                                        ));
                                                    }
                                                }
                                            }

                                            Err(e) => {
                                                return Err(e.push(FireError::InvalidInstruction(
                                                    instruction,
                                                )));
                                            }
                                        },

                                        Err(e) => {
                                            return Err(
                                                e.push(FireError::InvalidInstruction(instruction))
                                            );
                                        }
                                    }
                                }

                                Err(e) => {
                                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                                }
                            }
                        }

                        Err(e) => {
                            return Err(e.push(FireError::InvalidInstruction(instruction)));
                        }
                    }
                }

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }
        FireInstruction::Swap => {
            let a = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
                Ok(v) => v,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            let b = match env.get_thread_latest_binded_stated_cell(thread, 1).cloned() {
                Ok(v) => v,
                Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction))),
            };

            match env.pop_thread_stack_n_times(thread, 2) {
                Ok(()) => {}

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }

            match env.push_thread_binded_stated_cell(thread, a) {
                Ok(()) => {}

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }

            match env.push_thread_binded_stated_cell(thread, b) {
                Ok(()) => {}

                Err(e) => {
                    return Err(e.push(FireError::InvalidInstruction(instruction)));
                }
            }
        }
    }
    Ok(None)
}

/// The value read from an item, field or member of `base`. Everything reached
/// through a const base is const. Through a mutable base, a reference that was
/// stored read only (it came from a const) stays read only, while a scalar is
/// always a plain copy.
fn inherit_binding_from_base(base: &FireBindedCell, value: FireBindedCell) -> FireBindedCell {
    match base {
        FireBinded::Mutable(_) => local_binding_value(value),
        FireBinded::Immutable(_) => FireBinded::Immutable(value.value().clone()),
    }
}

/// Stores `value` in the field or member `name` of the object, type or module
/// at `ptr`, unless the field was declared const. `declares_const` is for the
/// declaration of a const field; otherwise a read-only `value` only makes the
/// stored reference read only, and the field can still be reassigned.
fn store_field(
    env: &mut FireEnv,
    ptr: FireHeapPtr,
    name: FireNamePoolPtr,
    value: FireBindedCell,
    declares_const: bool,
) -> Result<(), FireError> {
    if env.is_const_field(ptr, name) {
        return Err(FireError::CannotMutateImmutable);
    }

    let cell = if declares_const {
        FireBinded::Immutable(value.value().clone())
    } else {
        local_binding_value(value)
    };
    let is_read_only_value = !declares_const && matches!(cell, FireBinded::Immutable(_));

    let fields = match env.get_heap_mut(ptr) {
        Some(FireValue::Box(FireBox::Object(object))) => &mut object.fields,
        Some(FireValue::Box(FireBox::Type(FireType::Custom(custom_type)))) => {
            &mut custom_type.fields
        }
        Some(FireValue::Box(FireBox::Module(module))) => &mut module.members,
        Some(_) => return Err(FireError::ExpectedObject),
        None => return Err(FireError::HeapValueNotFound(ptr)),
    };

    fields.insert(name, cell);
    env.set_read_only_value(ptr, name, is_read_only_value);

    Ok(())
}

/// The fields of the value `cell` refers to that hold a read-only reference
/// but are not const, for a new value that copies its fields.
fn copied_read_only_values(
    env: &FireEnv,
    cell: &FireBindedCell,
) -> std::collections::HashSet<FireNamePoolPtr> {
    match cell.value() {
        FireCell::Reference(ptr) => env.read_only_values(*ptr),
        _ => std::collections::HashSet::new(),
    }
}

fn ensure_mutable_base(base: &FireBindedCell) -> Result<(), FireError> {
    match base {
        FireBinded::Mutable(_) => Ok(()),
        FireBinded::Immutable(_) => Err(FireError::CannotMutateImmutable),
    }
}

/// Replaces the vector on top of the stack (`args` in `f(a, args...)`) with
/// its items and returns the total number of arguments. The items of a const
/// vector are const too, as in `args[0]`.
fn spread_last_argument(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    fixed_args_count: usize,
    instruction: &FireInstruction,
) -> Result<usize, FireError> {
    match env.get_thread_stack_len(thread) {
        Ok(stack_len) if stack_len < fixed_args_count + 2 => {
            return Err(FireError::InvalidInstruction(instruction.clone()));
        }
        Ok(_) => {}
        Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction.clone()))),
    }

    let spread_cell = match env.get_thread_latest_binded_stated_cell(thread, 0).cloned() {
        Ok(cell) => cell,
        Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction.clone()))),
    };

    let mut values = match iterable_heap_value(env, &spread_cell) {
        Some(FireValue::Box(FireBox::Vector(vector))) => vector.values.clone(),
        _ => return Err(not_spreadable_error(env, &spread_cell)),
    };

    if matches!(spread_cell, FireBinded::Immutable(_)) {
        for value in &mut values {
            *value = inherit_binding_from_base(&spread_cell, value.clone());
        }
    }

    match env.pop_thread_stack_n_times(thread, 1) {
        Ok(()) => {}
        Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction.clone()))),
    }

    let args_count = match fixed_args_count.checked_add(values.len()) {
        Some(count) => count,
        None => return Err(FireError::ArithmeticOverflow),
    };

    for value in values {
        match env.push_thread_binded_stated_cell(thread, value) {
            Ok(()) => {}
            Err(e) => return Err(e.push(FireError::InvalidInstruction(instruction.clone()))),
        }
    }

    Ok(args_count)
}

fn not_spreadable_error(env: &FireEnv, cell: &FireBindedCell) -> FireError {
    match env.get_value_from_cell(cell.value().clone()) {
        Ok(value) => FireError::UnsupportedOperation(format!(
            "cannot spread {}: expected a vector",
            value_kind_name(&value)
        )),
        Err(e) => e,
    }
}

/// The vector or map a value refers to, following references.
fn iterable_heap_value<'a>(env: &'a FireEnv, cell: &FireBindedCell) -> Option<&'a FireValue> {
    let mut ptr = match cell.value() {
        FireCell::Reference(ptr) => *ptr,
        _ => return None,
    };

    loop {
        match env.get_heap(ptr) {
            Some(FireValue::Cell(FireCell::Reference(next))) => ptr = *next,
            other => return other,
        }
    }
}

fn not_iterable_error(env: &FireEnv, cell: &FireBindedCell) -> FireError {
    let kind = match env.get_value_from_cell(cell.value().clone()) {
        Ok(value) => value_kind_name(&value),
        Err(_) => "value",
    };

    FireError::InvalidIteration(format!(
        "'for each' iterates vectors and maps; this value is a {}",
        kind
    ))
}

fn object_index_error() -> FireError {
    FireError::CannotIndexValue(
        "objects are not indexable: read and write fields with '.' (o.x); for data keyed at runtime use a map ({\"x\" = 1})"
            .to_string(),
    )
}

const MAP_METHODS: [&str; 4] = ["has", "remove", "len", "keys"];

fn map_attribute_error(env: &FireEnv, name_ptr: FireNamePoolPtr) -> FireError {
    let name = env.get_pooled_name(name_ptr).cloned().unwrap_or_default();

    FireError::UnsupportedOperation(format!(
        "a map has no attribute '{}': entries are read and written with m[key]; '.' on a map only reaches the methods has, remove, len and keys",
        name
    ))
}

/// `m.name`: a native method of the map, else the custom access the host
/// registered for `name`. Entries are never attributes.
fn map_attribute_as_cell(
    env: &mut FireEnv,
    unit: &FireUnit,
    name_ptr: FireNamePoolPtr,
) -> Result<FireBindedCell, FireError> {
    if let Some(method) = map_method_as_cell(env, name_ptr) {
        return Ok(method);
    }

    match custom_access_as_cell(env, unit, name_ptr) {
        Some(value) => Ok(value),
        None => Err(map_attribute_error(env, name_ptr)),
    }
}

/// `m.has`, `m.remove`, `m.len` and `m.keys`, the native methods of a map;
/// `None` for any other name. Each method is one pinned native function,
/// shared by every map; the map arrives as the first argument of the method
/// call.
fn map_method_as_cell(env: &mut FireEnv, name_ptr: FireNamePoolPtr) -> Option<FireBindedCell> {
    let name = match env.get_pooled_name(name_ptr) {
        Some(name) => match MAP_METHODS.iter().find(|method| **method == name.as_str()) {
            Some(method) => *method,
            None => return None,
        },
        None => return None,
    };

    if let Some(ptr) = env.map_methods().get(name).copied() {
        return Some(FireBinded::Immutable(FireCell::Reference(ptr)));
    }

    let function = match name {
        "has" => FireFunction::new_native(|ctx| {
            let (map, key) = match map_method_args(ctx, "has", 1) {
                Ok(args) => args,
                Err(e) => return Err(e),
            };

            let key = match key {
                Some(key) => key,
                None => return Err(FireError::InvalidState("missing key".to_string())),
            };

            let has = match ctx.env().get_heap(map) {
                Some(FireValue::Box(FireBox::Map(map))) => map.has(&key),
                _ => return Err(FireError::ExpectedObject),
            };

            Ok(FireBinded::Mutable(FireCell::Bool(has)))
        }),

        "remove" => FireFunction::new_native(|ctx| {
            match ctx.get_arg_cell(0) {
                Some(FireBinded::Immutable(_)) => return Err(FireError::CannotMutateImmutable),
                _ => {}
            }

            let (map, key) = match map_method_args(ctx, "remove", 1) {
                Ok(args) => args,
                Err(e) => return Err(e),
            };

            let key = match key {
                Some(key) => key,
                None => return Err(FireError::InvalidState("missing key".to_string())),
            };

            let removed = match ctx.env_mut().get_heap_mut(map) {
                Some(FireValue::Box(FireBox::Map(map))) => map.remove(&key).is_some(),
                _ => return Err(FireError::ExpectedObject),
            };

            Ok(FireBinded::Mutable(FireCell::Bool(removed)))
        }),

        "len" => FireFunction::new_native(|ctx| {
            let (map, _) = match map_method_args(ctx, "len", 0) {
                Ok(args) => args,
                Err(e) => return Err(e),
            };

            let len = match ctx.env().get_heap(map) {
                Some(FireValue::Box(FireBox::Map(map))) => map.len(),
                _ => return Err(FireError::ExpectedObject),
            };

            Ok(FireBinded::Mutable(FireCell::Int(len as isize)))
        }),

        _ => FireFunction::new_native(|ctx| {
            let (map, _) = match map_method_args(ctx, "keys", 0) {
                Ok(args) => args,
                Err(e) => return Err(e),
            };

            let keys: Vec<FireMapKey> = match ctx.env().get_heap(map) {
                Some(FireValue::Box(FireBox::Map(map))) => map.keys().cloned().collect(),
                _ => return Err(FireError::ExpectedObject),
            };

            let mut cells = Vec::new();

            for key in keys {
                match ctx.env_mut().get_cell_from_value(key.to_value()) {
                    Ok(cell) => cells.push(FireBinded::Mutable(cell)),
                    Err(e) => return Err(e),
                }
            }

            Ok(ctx.create_mutable_box_binded_cell(FireBox::Vector(FireVector::new(cells))))
        }),
    };

    let ptr = env.create_heap_value(FireValue::Box(FireBox::Function(function)));

    env.pinned_mut().insert(ptr);
    env.map_methods_mut().insert(name, ptr);

    Some(FireBinded::Immutable(FireCell::Reference(ptr)))
}

/// The map (first argument) and, for methods that take one, the key.
fn map_method_args(
    ctx: &FireNativeFunctionCallContext,
    method: &str,
    params: usize,
) -> Result<(FireHeapPtr, Option<FireMapKey>), FireError> {
    let found = ctx.args_len().saturating_sub(1);

    if found != params {
        return Err(FireError::UnsupportedOperation(format!(
            "the map method '{}' takes {} argument{}, found {}",
            method,
            params,
            if params == 1 { "" } else { "s" },
            found
        )));
    }

    let mut map = match ctx.get_arg_cell(0) {
        Some(cell) => match cell.value() {
            FireCell::Reference(ptr) => *ptr,
            _ => return Err(FireError::ExpectedReference),
        },
        None => return Err(FireError::ExpectedReference),
    };

    while let Some(FireValue::Cell(FireCell::Reference(next))) = ctx.env().get_heap(map) {
        map = *next;
    }

    let key = if params == 1 {
        let cell = match ctx.get_arg_cell(1) {
            Some(cell) => cell.value().clone(),
            None => return Err(FireError::InvalidState("missing key".to_string())),
        };

        let value = match ctx.env().get_value_from_cell(cell) {
            Ok(value) => value,
            Err(e) => return Err(e),
        };

        match FireMapKey::from_value(&value) {
            Ok(key) => Some(key),
            Err(e) => return Err(e),
        }
    } else {
        None
    };

    Ok((map, key))
}

fn custom_access_as_cell(
    env: &mut FireEnv,
    unit: &FireUnit,
    name: FireNamePoolPtr,
) -> Option<FireBindedCell> {
    let ntv = match unit.custom_access().get(&name).cloned() {
        Some(v) => v,
        None => return None,
    };

    if let Some(cached) = env.custom_access_cache().get(&name).copied() {
        if let Some(FireValue::Box(FireBox::Function(FireFunction::Native(f)))) =
            env.get_heap(cached)
        {
            if std::rc::Rc::ptr_eq(&f.call, &ntv.call) {
                return Some(FireBinded::Immutable(FireCell::Reference(cached)));
            }
        }
    }

    let ptr = env.create_heap_value(FireValue::Box(FireBox::Function(FireFunction::Native(ntv))));

    env.pinned_mut().insert(ptr);
    env.custom_access_cache_mut().insert(name, ptr);

    Some(FireBinded::Immutable(FireCell::Reference(ptr)))
}

fn resolve_custom_call(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    unit: &FireUnit,
    instruction: FireInstruction,
    value: FireBindedCell,
) -> Result<FireBindedCell, FireError> {
    let custom_call = match unit.custom_call() {
        Some(custom_call) => custom_call.clone(),

        None => {
            return Err(
                FireError::CannotCallValue("value is not callable".to_string())
                    .push(FireError::InvalidInstruction(instruction)),
            );
        }
    };

    let args = vec![value];

    let mut ctx = FireNativeFunctionCallContext::new(env, thread, unit, args);

    let callable = match custom_call.call(&mut ctx) {
        Ok(callable) => callable,

        Err(e) => {
            return Err(e
                .push(FireError::CannotCallValue(
                    "custom call resolution failed".to_string(),
                ))
                .push(FireError::InvalidInstruction(instruction)));
        }
    };

    let callable_ptr = match callable.value() {
        FireCell::Reference(ptr) => *ptr,

        _ => {
            return Err(
                FireError::CannotCallValue("custom call expected callable".to_string())
                    .push(FireError::InvalidInstruction(instruction)),
            );
        }
    };

    match env.get_heap(callable_ptr) {
        Some(FireValue::Box(FireBox::Function(_))) => {}

        Some(_) => {
            return Err(
                FireError::CannotCallValue("custom call expected function".to_string())
                    .push(FireError::InvalidInstruction(instruction)),
            );
        }

        None => {
            return Err(FireError::HeapValueNotFound(callable_ptr));
        }
    }

    Ok(callable)
}

fn execute_callable_call(
    env: &mut FireEnv,
    thread: FireHeapPtr,
    unit: &FireUnit,
    args_count: usize,
    is_try: bool,
    call_position: Option<FirePosition>,
    instruction: FireInstruction,
) -> Result<(), FireError> {
    let callable = match env
        .get_thread_latest_binded_stated_cell(thread, args_count)
        .cloned()
    {
        Ok(callable) => callable,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let callable_ptr = match callable.value() {
        FireCell::Reference(ptr) => Some(*ptr),

        _ => None,
    };

    let is_function = match callable_ptr {
        Some(ptr) => match env.get_heap(ptr) {
            Some(FireValue::Box(FireBox::Function(_))) => true,

            Some(_) => false,

            None => {
                return Err(FireError::HeapValueNotFound(ptr));
            }
        },

        None => false,
    };

    if is_function {
        return env.execute_function_call(thread, args_count, is_try, call_position);
    }

    // Not a function: the unit's custom call hook resolves the function to
    // run, which then gets the called value as its first argument
    // (`v(a, b)` runs `f(v, a, b)`), whatever kind of value `v` is.
    let resolved =
        match resolve_custom_call(env, thread, unit, instruction.clone(), callable.clone()) {
            Ok(resolved) => resolved,

            Err(e) => return Err(e),
        };

    let args = match env.get_thread_latest_n_binded_stated_cells_cloned(thread, args_count) {
        Ok(args) => args,

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    };

    let stack_values_count = match args_count.checked_add(1) {
        Some(count) => count,

        None => {
            return Err(FireError::ArithmeticOverflow);
        }
    };

    match env.pop_thread_stack_n_times(thread, stack_values_count) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, resolved) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    match env.push_thread_binded_stated_cell(thread, callable) {
        Ok(()) => {}

        Err(e) => {
            return Err(e.push(FireError::InvalidInstruction(instruction)));
        }
    }

    // The resolved function's arguments: the called value, then the call's.
    let final_args_count = stack_values_count;

    for arg in args {
        match env.push_thread_binded_stated_cell(thread, arg) {
            Ok(()) => {}

            Err(e) => {
                return Err(e.push(FireError::InvalidInstruction(instruction)));
            }
        }
    }

    match env.execute_function_call(thread, final_args_count, is_try, call_position) {
        Ok(()) => Ok(()),

        Err(e) => Err(e.push(FireError::InvalidInstruction(instruction))),
    }
}

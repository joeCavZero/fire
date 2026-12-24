use crate::core::boxed::*;
use crate::core::cell::*;
use crate::core::colour::*;
use crate::core::env::*;
use crate::core::frame::*;
use crate::core::function::*;
use crate::core::instruction::*;
use crate::core::map::*;
use crate::core::operation::*;
use crate::core::position::*;
use crate::core::thread::*;
use crate::core::typing::*;
use crate::core::utils::*;
use crate::core::value::*;

pub trait FireGarbageCollectable {
    fn mark_and_sweep(&mut self);
}

/// What a heap slot costs whatever it holds: the value itself, its key and the
/// table around them.
const VALUE_COST: usize = std::mem::size_of::<(FireHeapPtr, FireColouredValue)>();

/// What a key costs in the tables of objects, types and modules.
const NAME_COST: usize = std::mem::size_of::<FireNamePoolPtr>();

const CELL_COST: usize = std::mem::size_of::<FireBindedCell>();

/// A cheap estimate of the bytes a value takes, without following references.
/// It only looks at lengths, so it does not count, for example, the text of
/// the keys of a map.
pub(crate) fn estimated_size(value: &FireValue) -> usize {
    let content = match value {
        FireValue::Cell(_) => 0,

        FireValue::Box(value) => match value {
            FireBox::String(text) => text.len(),
            FireBox::Vector(vector) => vector.values.len() * CELL_COST,
            // The key is stored twice: with its entry and in the index.
            FireBox::Map(map) => map.len() * (2 * std::mem::size_of::<FireMapKey>() + CELL_COST),
            FireBox::Object(object) => object.fields.len() * (NAME_COST + CELL_COST),
            FireBox::Module(module) => module.members.len() * (NAME_COST + CELL_COST),
            FireBox::Type(FireType::Custom(custom)) => {
                custom.fields.len() * (NAME_COST + CELL_COST)
            }
            FireBox::Type(_) => 0,
            FireBox::Thread(thread) => {
                thread.stack.len() * CELL_COST
                    + thread.frames.len() * std::mem::size_of::<FireFrame>()
            }
            FireBox::Function(FireFunction::Bytecode(function)) => {
                bytecode_size(function.bytecode.len())
            }
            FireBox::Operation(FireOperation::Bytecode(operation)) => {
                bytecode_size(operation.bytecode.len())
            }
            FireBox::Function(FireFunction::Native(_))
            | FireBox::Operation(FireOperation::Native(_)) => 0,
        },
    };

    VALUE_COST + content
}

fn bytecode_size(instructions: usize) -> usize {
    instructions * (std::mem::size_of::<FireInstruction>() + std::mem::size_of::<FirePosition>())
}

impl FireGarbageCollectable for FireEnv {
    fn mark_and_sweep(&mut self) {
        paint_all_red(self);

        let roots = collect_roots(self);

        mark(self, roots);

        let (values, bytes) = sweep(self);

        self.record_collection(values, bytes);
    }
}

fn paint_all_red(env: &mut FireEnv) {
    for (_, heap_value) in env.heap_mut().iter_mut() {
        heap_value.colour = FireColour::Red;
    }
}

fn collect_roots(env: &FireEnv) -> Vec<FireHeapPtr> {
    let mut roots = Vec::new();

    for ptr in env.pinned().iter() {
        roots.push(*ptr);
    }

    for ptr in env.active_threads().iter() {
        roots.push(*ptr);
    }

    roots
}

/// Marks everything reachable from `pending`. The values still to visit are
/// kept here and not on the native stack, so a long chain of values cannot
/// overflow it.
fn mark(env: &mut FireEnv, mut pending: Vec<FireHeapPtr>) {
    while let Some(ptr) = pending.pop() {
        let heap_value = match env.get_coloured_heap_mut(ptr) {
            Some(value) => value,
            None => continue,
        };

        if heap_value.colour == FireColour::Black {
            continue;
        }

        heap_value.colour = FireColour::Black;

        collect_value_children(&heap_value.value, &mut pending);
    }
}

/// Frees what was not marked; returns how many values are left and their
/// estimated size, which includes what they grew since they were created.
fn sweep(env: &mut FireEnv) -> (usize, usize) {
    let mut values = 0;
    let mut bytes = 0;

    env.heap_mut().retain(|_, heap_value| {
        let survives = heap_value.colour == FireColour::Black;

        if survives {
            values += 1;
            bytes += estimated_size(&heap_value.value);
        }

        survives
    });

    (values, bytes)
}

fn collect_value_children(value: &FireValue, children: &mut Vec<FireHeapPtr>) {
    match value {
        FireValue::Cell(cell) => {
            collect_cell_children(cell, children);
        }

        FireValue::Box(value) => {
            collect_box_children(value, children);
        }
    }
}

fn collect_cell_children(cell: &FireCell, children: &mut Vec<FireHeapPtr>) {
    if let FireCell::Reference(ptr) = cell {
        children.push(*ptr);
    }
}

fn collect_box_children(value: &FireBox, children: &mut Vec<FireHeapPtr>) {
    match value {
        FireBox::String(_) => {}

        FireBox::Vector(vector) => {
            for item in vector.values.iter() {
                collect_cell_children(item.value(), children);
            }
        }

        FireBox::Map(map) => {
            for item in map.values() {
                collect_cell_children(item.value(), children);
            }
        }

        FireBox::Object(object) => {
            for (_, item) in object.fields.iter() {
                collect_cell_children(item.value(), children);
            }
        }

        FireBox::Thread(thread) => {
            match &thread.state {
                FireThreadState::Waiting(ptr) => {
                    children.push(*ptr);
                }

                _ => {}
            }

            for cell in thread.stack.iter() {
                collect_cell_children(cell.value(), children);
            }

            for frame in thread.frames.iter() {
                children.push(frame.procedure);
            }

            match &thread.result {
                FireThreadResult::Returned(cell) => {
                    collect_cell_children(cell.value(), children);
                }

                FireThreadResult::Pending | FireThreadResult::Failed(_) => {}
            }
        }

        FireBox::Function(function) => {
            collect_function_children(function, children);
        }

        FireBox::Operation(operation) => {
            collect_operation_children(operation, children);
        }

        FireBox::Module(module) => {
            for (_, member) in module.members.iter() {
                collect_cell_children(member.value(), children);
            }
        }

        FireBox::Type(value) => {
            collect_type_children(value, children);
        }
    }
}

fn collect_function_children(function: &FireFunction, children: &mut Vec<FireHeapPtr>) {
    match function {
        FireFunction::Bytecode(func) => {
            for ptr in func.using_values.iter() {
                children.push(*ptr);
            }

            for constant in func.consts.iter() {
                collect_value_children(constant, children);
            }

            for instruction in func.bytecode.iter() {
                collect_instruction_children(instruction, children);
            }
        }

        FireFunction::Native(_) => {}
    }
}

fn collect_operation_children(operation: &FireOperation, children: &mut Vec<FireHeapPtr>) {
    match operation {
        FireOperation::Bytecode(operation) => {
            for ptr in operation.using_values.iter() {
                children.push(*ptr);
            }

            for constant in operation.consts.iter() {
                collect_value_children(constant, children);
            }

            for instruction in operation.bytecode.iter() {
                collect_instruction_children(instruction, children);
            }
        }

        FireOperation::Native(_) => {}
    }
}

fn collect_type_children(value: &FireType, children: &mut Vec<FireHeapPtr>) {
    match value {
        FireType::Custom(custom_type) => {
            for (_, item) in custom_type.fields.iter() {
                collect_cell_children(item.value(), children);
            }
        }

        _ => {}
    }
}

fn collect_instruction_children(instruction: &FireInstruction, children: &mut Vec<FireHeapPtr>) {
    match instruction {
        FireInstruction::PushHeap(ptr) | FireInstruction::PushHeapRef(ptr) => {
            children.push(*ptr);
        }

        _ => {}
    }
}

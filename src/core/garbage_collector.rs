use crate::core::boxed::*;
use crate::core::cell::*;
use crate::core::colour::*;
use crate::core::env::*;
use crate::core::function::*;
use crate::core::instruction::*;
use crate::core::operation::*;
use crate::core::thread::*;
use crate::core::typing::*;
use crate::core::utils::*;
use crate::core::value::*;

pub trait FireGarbageCollectable {
    fn mark_and_sweep(&mut self);
}

impl FireGarbageCollectable for FireEnv {
    fn mark_and_sweep(&mut self) {
        paint_all_red(self);

        let roots = collect_roots(self);

        for root in roots {
            mark_ptr(self, root);
        }

        sweep(self);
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

fn mark_ptr(env: &mut FireEnv, ptr: FireHeapPtr) {
    let children = {
        let heap_value = match env.get_coloured_heap_mut(ptr) {
            Some(value) => value,
            None => return,
        };

        if heap_value.colour == FireColour::Black {
            return;
        }

        heap_value.colour = FireColour::Black;

        collect_children(&heap_value.value)
    };

    for child in children {
        mark_ptr(env, child);
    }
}

fn collect_children(value: &FireValue) -> Vec<FireHeapPtr> {
    let mut children = Vec::new();

    collect_value_children(value, &mut children);

    children
}

fn sweep(env: &mut FireEnv) {
    env.heap_mut()
        .retain(|_, heap_value| heap_value.colour == FireColour::Black);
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

        FireType::Vector(inner) => {
            collect_type_children(inner, children);
        }

        FireType::Map(key, value) => {
            collect_type_children(key, children);
            collect_type_children(value, children);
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

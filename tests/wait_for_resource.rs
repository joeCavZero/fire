//! `ctx.wait_for_resource`: a native function waits for a value of the host and
//! is called again when some native code wakes it.

// As in every native function: the size of `FireError` is not up to this file.
#![allow(clippy::result_large_err)]

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use fire::core::*;

const DEADLOCK: &str = "deadlock: every thread is waiting and none can wake the others";

fn nil() -> FireBindedCell {
    FireBinded::Mutable(FireCell::Nil)
}

fn int(value: usize) -> FireBindedCell {
    FireBinded::Mutable(FireCell::Int(value as isize))
}

fn reference(cell: Option<&FireBindedCell>) -> FireHeapPtr {
    match cell.map(|cell| cell.value()) {
        Some(FireCell::Reference(ptr)) => *ptr,
        other => panic!("expected a reference, got {:?}", other),
    }
}

fn rest(ctx: &FireNativeFunctionCallContext) -> Vec<FireBindedCell> {
    (1..ctx.args_len())
        .filter_map(|index| ctx.get_arg_cell(index).cloned())
        .collect()
}

/// Takes the last item of the vector `ptr`, or waits for it.
fn take_or_wait(
    ctx: &mut FireNativeFunctionCallContext,
    ptr: FireHeapPtr,
) -> Result<FireBindedCell, FireError> {
    if let FireValue::Box(FireBox::Vector(vector)) = ctx.get_value_mut(ptr)?
        && let Some(item) = vector.values.pop()
    {
        return Ok(item);
    }

    ctx.wait_for_resource(ptr)?;
    Ok(int(1000))
}

/// The resource is a vector: `take(v)` waits until it has an item, `put(v, x)`
/// adds one and wakes a thread, `put_quietly(v, x)` wakes none, and `wake(v)`
/// and `wake_all(v)` only wake, and say how many. `calls` counts how many times
/// `take` was called.
fn host_unit(env: &mut FireEnv, calls: Rc<Cell<usize>>) -> FireUnit {
    let mut unit = FireUnit::library();
    let mut function = |name: &str, f: fn(&mut FireNativeFunctionCallContext) -> _| {
        unit.register_immutable_native_function(env, name, f)
            .expect("registered");
    };

    fn add(ctx: &mut FireNativeFunctionCallContext) -> Result<FireHeapPtr, FireError> {
        let ptr = reference(ctx.get_arg_cell(0));
        let item = ctx.get_arg_cell(1).cloned().expect("an item");
        match ctx.get_value_mut(ptr)? {
            FireValue::Box(FireBox::Vector(vector)) => vector.push(item),
            _ => return Err(FireError::ExpectedVector),
        }
        Ok(ptr)
    }

    function("spawn", |ctx| {
        let function = reference(ctx.get_arg_cell(0));
        let args = rest(ctx);
        let thread = ctx
            .env_mut()
            .create_thread(function, 0, args, FireThreadState::Running);
        Ok(FireBinded::Mutable(FireCell::Reference(thread)))
    });
    function("pause", |ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        ctx.env_mut()
            .set_thread_state(ptr, FireThreadState::Paused)?;
        Ok(nil())
    });
    function("yield_now", |ctx| {
        ctx.yield_now()?;
        Ok(nil())
    });
    function("collect", |ctx| {
        ctx.env_mut().mark_and_sweep();
        Ok(nil())
    });
    function("call_back", |ctx| {
        let callable = ctx.get_arg_cell(0).cloned().expect("a function");
        let args = rest(ctx);
        let thread = ctx.thread();
        let unit = ctx.unit().clone();
        call_function_sync(ctx.env_mut(), thread, &unit, callable, args)
    });
    function("join", |ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        match ctx.get_value(ptr) {
            Some(FireValue::Box(FireBox::Thread(thread))) => {
                if let FireThreadResult::Returned(value) = &thread.result {
                    return Ok(value.clone());
                }
            }
            _ => return Err(FireError::ExpectedThread),
        }
        ctx.wait_for_thread(ptr)?;
        Ok(nil())
    });
    function("put", |ctx| {
        let ptr = add(ctx)?;
        let woke = ctx.env_mut().wake_thread(ptr)?;
        Ok(FireBinded::Mutable(FireCell::Bool(woke)))
    });
    function("put_quietly", |ctx| {
        add(ctx)?;
        Ok(nil())
    });
    function("wake", |ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        let woke = ctx.env_mut().wake_thread(ptr)?;
        Ok(int(usize::from(woke)))
    });
    function("wake_all", |ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        let count = ctx.env_mut().wake_threads(ptr)?;
        Ok(int(count))
    });
    function("wait_any", |ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        ctx.wait_for_resource(ptr)?;
        Ok(nil())
    });
    function("wait_missing", |ctx| {
        ctx.wait_for_resource(FireHeapPtr(usize::MAX))?;
        Ok(nil())
    });

    unit.register_immutable_native_function(env, "take", move |ctx| {
        calls.set(calls.get() + 1);
        let ptr = reference(ctx.get_arg_cell(0));
        take_or_wait(ctx, ptr)
    })
    .expect("registered");
    unit.register_immutable_native_operation(env, "taken", |ctx| {
        let ptr = reference(Some(ctx.get_right_cell()));
        if let FireValue::Box(FireBox::Vector(vector)) = ctx.get_value_mut(ptr)?
            && let Some(item) = vector.values.pop()
        {
            return Ok(item);
        }
        ctx.wait_for_resource(ptr)?;
        Ok(nil())
    })
    .expect("registered");
    // Not a call of its own: `[] + 0` asks from the operator hook.
    unit.register_custom_add(|ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        take_or_wait(ctx, ptr)
    })
    .expect("registered");
    unit
}

/// What `main` returned, or its error, and how many times `take` was called.
/// The program runs in another thread, so that one that never ends is a test
/// that fails.
fn run(main: &str) -> (Result<isize, String>, usize) {
    let (sender, receiver) = mpsc::channel();
    let source = main.to_string();

    std::thread::spawn(move || {
        let calls = Rc::new(Cell::new(0));
        let mut env = FireEnv::new();
        let unit = host_unit(&mut env, calls.clone());
        let program = env
            .load_program_from_source_using(&source, &unit, 0)
            .expect("compiles");
        env.run(program.init().expect("init"), &program)
            .expect("program init");
        let result = match env.run_global_function("main", &program, vec![]) {
            Ok(cell) => match cell.value() {
                FireCell::Int(value) => Ok(*value),
                other => Err(format!("not an int: {:?}", other)),
            },
            Err(e) => Err(format!("{}", e)),
        };
        let _ = sender.send((result, calls.get()));
    });

    receiver
        .recv_timeout(Duration::from_secs(20))
        .unwrap_or_else(|e| panic!("{:?} did not end: {}", main, e))
}

fn assert_int(main: &str, expected: isize) {
    assert_eq!(run(main).0, Ok(expected), "{}", main);
}

fn assert_error(main: &str, needle: &str) {
    match run(main).0 {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", main, value),
        Err(e) => assert!(e.contains(needle), "{}: {}", main, e),
    }
}

#[test]
fn wake_thread_makes_the_call_again() {
    let main = "func give(v) { for (var i = 0; i < 50; i++) { yield_now(); } put(v, 7); }
                func main() { var v = []; spawn(give, v); return take(v) + 1; }";
    // Once to ask, once when there is an item.
    assert_eq!(run(main), (Ok(8), 2));
}

#[test]
fn a_thread_that_wakes_for_nothing_waits_again() {
    let main = "func give(v) {
                    for (var i = 0; i < 50; i++) { yield_now(); }
                    wake(v);
                    for (var i = 0; i < 50; i++) { yield_now(); }
                    put(v, 7);
                }
                func main() { var v = []; spawn(give, v); return take(v); }";
    assert_eq!(run(main), (Ok(7), 3));
}

const WAITERS: &str = "
    var done = [];
    func waiter(v) { put_quietly(done, take(v)); }
    func total() { var sum = 0; for each item in done { sum += item; } return sum; }
    func wait_a_little() { for (var i = 0; i < 50; i++) { yield_now(); } }
";

#[test]
fn wake_thread_wakes_only_one() {
    assert_int(
        &format!(
            "{} func main() {{
                 var v = [];
                 for (var i = 0; i < 3; i++) {{ spawn(waiter, v); }}
                 wait_a_little();
                 put_quietly(v, 1); put_quietly(v, 1); put_quietly(v, 1);
                 var woke = wake(v);
                 wait_a_little();
                 return woke * 10 + total();
             }}",
            WAITERS
        ),
        11,
    );
}

#[test]
fn wake_threads_wakes_all_of_them() {
    assert_int(
        &format!(
            "{} func main() {{
                 var v = []; var other = [];
                 for (var i = 0; i < 3; i++) {{ spawn(waiter, v); }}
                 spawn(waiter, other);
                 wait_a_little();
                 put_quietly(v, 1); put_quietly(v, 1); put_quietly(v, 1);
                 var woke = wake_all(v);
                 wait_a_little();
                 return woke * 100 + total() * 10 + wake_all(v);
             }}",
            WAITERS
        ),
        330,
    );
}

#[test]
fn native_operations_can_wait_too() {
    assert_int(
        "func give(v) { yield_now(); put(v, 7); }
         func main() { var v = []; spawn(give, v); return 0 taken v; }",
        7,
    );
}

#[test]
fn a_deadlock_is_an_error() {
    // Alone.
    assert_error("func main() { return take([]); }", DEADLOCK);
    // It is not an error of the thread.
    assert_error("func main() { return try take([]) else 1; }", DEADLOCK);
    // All of them.
    assert_error(
        "func main() { for (var i = 0; i < 3; i++) { spawn(take, []); } return take([]); }",
        DEADLOCK,
    );
    // Waiting for a thread that waits.
    assert_error("func main() { return join(spawn(take, [])); }", DEADLOCK);
    // A paused thread wakes nobody.
    assert_error(
        "func work() { while true { yield_now(); } }
         func main() { pause(spawn(work)); return take([]); }",
        DEADLOCK,
    );
}

#[test]
fn it_is_not_a_deadlock_while_something_runs() {
    // The thread that waits is not the main one.
    assert_int(
        "func main() { spawn(take, []); for (var i = 0; i < 50; i++) { yield_now(); } return 5; }",
        5,
    );
}

#[test]
fn inside_call_function_sync_it_is_an_error() {
    let message = "cannot wait for a resource inside a function called by native code";

    assert_error(
        "func f(v) { return take(v); } func main() { return call_back(f, []); }",
        message,
    );
    // The thread is not left waiting, and can wait afterwards.
    assert_int(
        "func f(v) { return take(v); }
         func give(v) { yield_now(); put(v, 7); }
         func main() {
             var v = [];
             var r = try call_back(f, v) else 5;
             spawn(give, v);
             return r * 10 + take(v);
         }",
        57,
    );
}

#[test]
fn what_cannot_be_waited_for() {
    assert_error(
        "func f() {} func main() { return wait_any(spawn(f)); }",
        "a thread is not a resource",
    );
    assert_error(
        "func main() { return wait_missing(); }",
        "HeapValueNotFound",
    );
    // From a hook.
    assert_error(
        "func main() { return [] + 0; }",
        "only a native function or operation can wait for a resource, not a hook",
    );
}

#[test]
fn the_resource_is_kept_while_a_thread_waits_for_it() {
    // Only who waits refers to the vector, which has to outlive collections.
    let calls = Rc::new(Cell::new(0));
    let mut env = FireEnv::new();
    let unit = host_unit(&mut env, calls);
    let resource = env.create_heap_value(FireValue::Box(FireBox::Vector(FireVector::new_empty())));
    env.pinned_mut().insert(resource);

    let program = env
        .load_program_from_source_using(
            "func main(v) { return spawn(take, v); }
             func rest() { for (var i = 0; i < 50; i++) { yield_now(); } collect(); }",
            &unit,
            0,
        )
        .expect("compiles");
    env.run(program.init().expect("init"), &program)
        .expect("program init");

    let argument = FireBinded::Mutable(FireCell::Reference(resource));
    let thread = env
        .run_global_function("main", &program, vec![argument])
        .expect("runs");
    let thread = reference(Some(&thread));
    env.run_global_function("rest", &program, vec![])
        .expect("runs");

    env.pinned_mut().remove(&resource);

    // Nothing but the state of the thread refers to it.
    match env.get_heap_mut(thread) {
        Some(FireValue::Box(FireBox::Thread(thread))) => {
            assert!(matches!(thread.state, FireThreadState::Waiting(ptr) if ptr == resource));
            thread.stack.clear();
        }
        other => panic!("expected a thread, got {:?}", other),
    }

    env.mark_and_sweep();
    assert!(env.get_heap(resource).is_some());

    env.set_thread_state(thread, FireThreadState::Cancelled)
        .expect("a thread");
    env.mark_and_sweep();
    assert!(env.get_heap(resource).is_none());
}

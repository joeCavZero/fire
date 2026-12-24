//! `ctx.wait_for_thread`: a native function waits for another thread and is
//! called again when it is done.

use std::cell::Cell;
use std::rc::Rc;

use fire::core::*;

fn nil() -> FireBindedCell {
    FireBinded::Mutable(FireCell::Nil)
}

fn reference(cell: Option<&FireBindedCell>) -> FireHeapPtr {
    match cell.map(|cell| cell.value()) {
        Some(FireCell::Reference(ptr)) => *ptr,
        other => panic!("expected a reference, got {:?}", other),
    }
}

/// The result of the thread `ptr`: `None` while it has none.
fn done(value: Option<&FireValue>) -> Option<Result<FireBindedCell, FireError>> {
    match value {
        Some(FireValue::Box(FireBox::Thread(thread))) => match &thread.result {
            FireThreadResult::Returned(value) => Some(Ok(value.clone())),
            FireThreadResult::Failed(e) => Some(Err((**e).clone())),
            FireThreadResult::Pending => {
                matches!(thread.state, FireThreadState::Cancelled).then(|| Ok(nil()))
            }
        },
        _ => Some(Err(FireError::ExpectedThread)),
    }
}

/// `spawn(f, args...)`, `join(t, extra...)`, `cancel(t)`, `yield_now()`,
/// `call_back(f, args...)` (with `call_function_sync`), `self_wait()`,
/// `wait_and_fail(t)` and the operation `a joined t`. `calls` counts how many
/// times `join` was called.
fn host_unit(env: &mut FireEnv, calls: Rc<Cell<usize>>) -> FireUnit {
    let mut unit = FireUnit::library();
    let mut function = |name: &str, f: fn(&mut FireNativeFunctionCallContext) -> _| {
        unit.register_immutable_native_function(env, name, f)
            .expect("registered");
    };

    function("spawn", |ctx| {
        let function = reference(ctx.get_arg_cell(0));
        let args = rest(ctx);
        let thread = ctx
            .env_mut()
            .create_thread(function, 0, args, FireThreadState::Running);
        Ok(FireBinded::Mutable(FireCell::Reference(thread)))
    });
    function("cancel", |ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        ctx.env_mut()
            .set_thread_state(ptr, FireThreadState::Cancelled)?;
        Ok(nil())
    });
    function("yield_now", |ctx| {
        ctx.yield_now()?;
        Ok(nil())
    });
    function("call_back", |ctx| {
        let callable = ctx.get_arg_cell(0).cloned().expect("a function");
        let args = rest(ctx);
        let thread = ctx.thread();
        let unit = ctx.unit().clone();
        call_function_sync(ctx.env_mut(), thread, &unit, callable, args)
    });
    function("self_wait", |ctx| {
        let thread = ctx.thread();
        ctx.wait_for_thread(thread)?;
        Ok(nil())
    });
    function("wait_and_fail", |ctx| {
        let ptr = reference(ctx.get_arg_cell(0));
        ctx.wait_for_thread(ptr)?;
        Err(FireError::InvalidState("changed its mind".to_string()))
    });

    unit.register_immutable_native_function(env, "join", move |ctx| {
        calls.set(calls.get() + 1);
        let ptr = reference(ctx.get_arg_cell(0));
        match done(ctx.get_value(ptr)) {
            // `join(t, x)` gives `x`, to check the arguments of the last call.
            Some(Ok(value)) => Ok(ctx.get_arg_cell(1).cloned().unwrap_or(value)),
            Some(Err(e)) => Err(e),
            None => {
                // Changing the arguments does not change the next call.
                if let Some(arg) = ctx.get_arg_cell_mut(1) {
                    *arg = nil();
                }
                ctx.wait_for_thread(ptr)?;
                Ok(FireBinded::Mutable(FireCell::Int(-1)))
            }
        }
    })
    .expect("registered");
    unit.register_immutable_native_operation(env, "joined", |ctx| {
        let ptr = reference(Some(ctx.get_right_cell()));
        match done(ctx.get_value(ptr)) {
            Some(result) => result,
            None => {
                ctx.wait_for_thread(ptr)?;
                Ok(nil())
            }
        }
    })
    .expect("registered");
    // Not a call of its own: `[t] + 0` asks from the operator hook.
    unit.register_custom_add(|ctx| {
        let ptr = match ctx.get_arg_value(0).as_ref().map(|value| value.value()) {
            Some(FireValue::Box(FireBox::Vector(vector))) => reference(vector.values.first()),
            _ => return Err(FireError::ExpectedVector),
        };
        ctx.wait_for_thread(ptr)?;
        Ok(nil())
    })
    .expect("registered");
    unit
}

fn rest(ctx: &FireNativeFunctionCallContext) -> Vec<FireBindedCell> {
    (1..ctx.args_len())
        .filter_map(|index| ctx.get_arg_cell(index).cloned())
        .collect()
}

const WORK: &str = "
    var log = 0;
    func slow(n) { for (var i = 0; i < 50; i++) { yield_now(); } log += 1; return n; }
    func bad() { for (var i = 0; i < 50; i++) { yield_now(); } return 1 / 0; }
";

fn run_counting(main: &str) -> (Result<FireCell, FireError>, usize) {
    let calls = Rc::new(Cell::new(0));
    let mut env = FireEnv::new();
    let unit = host_unit(&mut env, calls.clone());
    let program = env
        .load_program_from_source_using(&format!("{} {}", WORK, main), &unit, 0)
        .expect("compiles");
    env.run(program.init().expect("init"), &program)
        .expect("program init");
    let result = env
        .run_global_function("main", &program, vec![])
        .map(|cell| cell.value().clone());
    (result, calls.get())
}

fn assert_int(main: &str, expected: isize) {
    match run_counting(main).0 {
        Ok(FireCell::Int(value)) => assert_eq!(value, expected, "{}", main),
        other => panic!("expected {} from {:?}, got {:?}", expected, main, other),
    }
}

fn assert_error(main: &str, needle: &str) {
    match run_counting(main).0 {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", main, value),
        Err(e) => assert!(format!("{}", e).contains(needle), "{}: {}", main, e),
    }
}

#[test]
fn the_call_returns_the_result_of_the_other_thread() {
    let main = "func main() { var t = spawn(slow, 7); return 1 + join(t) * 10 + log * 100; }";
    let (result, calls) = run_counting(main);
    assert!(matches!(result, Ok(FireCell::Int(171))), "{:?}", result);
    // Once to ask, once when the thread is done.
    assert_eq!(calls, 2);
}

#[test]
fn a_thread_that_is_already_done_is_not_waited_for() {
    let (result, calls) =
        run_counting("func main() { var t = spawn(slow, 7); return join(t) + join(t); }");
    assert!(matches!(result, Ok(FireCell::Int(14))), "{:?}", result);
    assert_eq!(calls, 3);
}

#[test]
fn the_repeated_call_gets_the_same_arguments() {
    assert_int("func main() { return join(spawn(slow, 7), 9); }", 9);
}

#[test]
fn several_threads() {
    assert_int(
        "func pair() { return join(spawn(slow, 2)) + join(spawn(slow, 3)); }
         func main() {
             var a = spawn(pair);
             var b = spawn(slow, 10);
             var c = spawn(func(t) { return join(t); }, b);
             return join(a) * 100 + join(c) + join(b);
         }",
        520,
    );
}

#[test]
fn the_error_of_the_other_thread() {
    assert_error("func main() { return join(spawn(bad)); }", "DivisionByZero");
    // The one waiting is another thread.
    assert_error(
        "func main() { return join(spawn(func() { return join(spawn(bad)); })); }",
        "DivisionByZero",
    );
}

#[test]
fn with_try() {
    assert_int("func main() { return try join(spawn(bad)) else 5; }", 5);
    assert_int("func main() { return try join(spawn(slow, 7)) else 5; }", 7);
    assert_int(
        "func main() {
             var s = 0;
             for (var i = 0; i < 5; i++) {
                 s += try join(spawn(bad)) else 1;
                 s += try join(spawn(slow, 10)) else 1000;
             }
             return s;
         }",
        55,
    );
}

#[test]
fn a_cancelled_thread_wakes_the_one_waiting() {
    assert_int(
        "func main() {
             var t = spawn(func() { while true { yield_now(); } });
             spawn(func(t) { slow(0); cancel(t); }, t);
             if join(t) == nil { return 1; }
             return 0;
         }",
        1,
    );
}

#[test]
fn native_operations_can_wait_too() {
    assert_int(
        "func main() { var t = spawn(slow, 7); return 0 joined t; }",
        7,
    );
    assert_int(
        "func main() { var t = spawn(bad); return try 0 joined t else 4; }",
        4,
    );
}

#[test]
fn inside_call_function_sync_it_is_an_error() {
    let message = "cannot wait for a thread inside a function called by native code";
    let wait = "func wait(t) { return join(t); }";

    assert_error(
        &format!(
            "{} func main() {{ return call_back(wait, spawn(slow, 7)); }}",
            wait
        ),
        message,
    );
    // The thread is not left waiting, and can wait afterwards.
    assert_int(
        &format!(
            "{} func main() {{
                 var t = spawn(slow, 7);
                 var r = try call_back(wait, t) else 5;
                 return r * 10 + join(t);
             }}",
            wait
        ),
        57,
    );
    // A thread that is done can be read there.
    assert_int(
        &format!(
            "{} func main() {{ var t = spawn(slow, 7); join(t); return call_back(wait, t); }}",
            wait
        ),
        7,
    );
}

#[test]
fn what_cannot_be_waited_for() {
    assert_error(
        "func main() { self_wait(); }",
        "a thread cannot wait for itself",
    );
    assert_error("func main() { join([1]); }", "ExpectedThread");
    // The mark does not stay for the next native call.
    assert_error(
        "func main() { return [spawn(slow, 1)] + 0; }",
        "only a native function or operation can wait for a thread",
    );
    assert_int(
        "func add(t) { return [t] + 0; }
         func main() { var t = spawn(slow, 7); var r = try add(t) else 5; return r * 10 + join(t); }",
        57,
    );
}

#[test]
fn an_error_after_asking_to_wait_comes_first() {
    assert_error(
        "func main() { return wait_and_fail(spawn(slow, 7)); }",
        "changed its mind",
    );
    assert_int(
        "func main() {
             var t = spawn(slow, 7);
             var r = try wait_and_fail(t) else 5;
             var before = log;
             return r * 100 + before * 10 + join(t);
         }",
        507,
    );
}

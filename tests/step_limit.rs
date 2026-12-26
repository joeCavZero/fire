//! `FireEnv::set_max_steps`: the most instructions a run can execute. In every
//! case the environment is good for the next run.

mod common;

use std::time::{Duration, Instant};

use common::check_int;
use fire::core::*;

const LIMIT: u64 = 100_000;

fn nil() -> FireBindedCell {
    FireBinded::Mutable(FireCell::Nil)
}

fn reference(ctx: &FireNativeFunctionCallContext, index: usize) -> FireHeapPtr {
    match ctx.get_arg_cell(index).map(|cell| cell.value()) {
        Some(FireCell::Reference(ptr)) => *ptr,
        other => panic!("expected a reference, got {:?}", other),
    }
}

/// - `spawn(f)`: starts a thread;
/// - `sleep()`: for a minute;
/// - `wait()`: for a resource nobody wakes;
/// - `call_back(f)`: `call_function_sync`;
/// - `isolated(f)`: `run_isolated`;
/// - `ignore(f)`: `call_back` and `isolated`, hiding their errors.
fn host_unit(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();
    let mut function = |name: &str, f: fn(&mut FireNativeFunctionCallContext) -> _| {
        unit.register_immutable_native_function(env, name, f)
            .expect("registered");
    };

    function("spawn", |ctx| {
        let function = reference(ctx, 0);
        let running = FireThreadState::Running;
        let thread = ctx.env_mut().create_thread(function, 0, vec![], running);
        Ok(FireBinded::Mutable(FireCell::Reference(thread)))
    });
    function("sleep", |ctx| {
        let until = FireInstant::now() + Duration::from_secs(60);
        ctx.set_current_thread_state(FireThreadState::Sleeping(until))?;
        Ok(nil())
    });
    function("wait", |ctx| {
        let resource = ctx.create_box(FireBox::Vector(FireVector::new_empty()));
        ctx.wait_for_resource(resource)?;
        Ok(nil())
    });
    function("call_back", call_back);
    function("isolated", isolated);
    function("ignore", |ctx| {
        let _ = call_back(ctx);
        let _ = isolated(ctx);
        Ok(nil())
    });

    unit
}

fn call_back(ctx: &mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError> {
    let callable = ctx.get_arg_cell(0).cloned().expect("a function");
    let thread = ctx.thread();
    let unit = ctx.unit().clone();
    call_function_sync(ctx.env_mut(), thread, &unit, callable, vec![])
}

fn isolated(ctx: &mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError> {
    let function = reference(ctx, 0);
    let unit = ctx.unit().clone();
    ctx.env_mut().run_isolated(function, &unit)
}

fn load(source: &str) -> (FireEnv, FireUnit) {
    let mut env = FireEnv::new();
    let library = host_unit(&mut env);
    let source = format!("{source}\nfunc next() {{ return 7; }}");
    let unit = match env.load_program_from_source_using(&source, &library, 0) {
        Ok(unit) => unit,
        Err(e) => panic!("{source}: {e}"),
    };
    env.run(unit.init().expect("init"), &unit)
        .expect("program init");
    (env, unit)
}

fn call(env: &mut FireEnv, unit: &FireUnit, name: &str) -> Result<FireCell, FireError> {
    env.run_global_function(name, unit, vec![])
        .map(|cell| cell.value().clone())
}

/// `main` passes the limit; the run after it works.
fn assert_limited(source: &str) -> (FireEnv, FireError) {
    let (mut env, unit) = load(source);
    env.set_max_steps(Some(LIMIT));

    let error = match call(&mut env, &unit, "main") {
        Ok(value) => panic!("{source}: expected the limit, got {value:?}"),
        Err(e) => e,
    };
    assert!(error.is_step_limit(), "{source}: {error}");
    assert!(
        matches!(error, FireError::PositionedError { .. }),
        "{source}: no position in {error}"
    );
    assert!(env.active_threads().is_empty(), "{source}");

    check_int(source, call(&mut env, &unit, "next"), 7);
    (env, error)
}

// ---------------------------------------------------------------- what is limited

#[test]
fn an_endless_loop() {
    assert_limited("func main() { while true {} }");
    assert_limited("func main() { var i = 0; while true { i = 1 - i; } }");
}

#[test]
fn a_try_does_not_escape() {
    assert_limited("func f() { return 1 / 0; } func main() { while true { try f(); } }");
    assert_limited("func f() { while true {} } func main() { while true { try f(); } }");
    assert_limited("func f() { while true {} } func main() { return try f() else 1; }");
}

#[test]
fn recursion() {
    // The limit of calls stops each branch, but not the tree of them.
    assert_limited("func f() { try f(); return f(); } func main() { return f(); }");
}

#[test]
fn the_threads_of_a_run_count_together() {
    // Each of the three alone is far from the limit.
    let count = "func count() { for (var i = 0; i < 1500; i++) {} }";
    let (mut env, unit) = load(&format!(
        "{count} func main() {{ count(); return 1; }}
         var done = 0;
         func part() {{ count(); done++; }}
         func all() {{ spawn(part); spawn(part); part(); while done < 3 {{}} return 1; }}"
    ));
    let steps = steps_of(&mut env, &unit, "main");
    env.set_max_steps(Some(steps * 2));
    check_int("main", call(&mut env, &unit, "main"), 1);
    let error = call(&mut env, &unit, "all").expect_err("the limit");
    assert!(error.is_step_limit(), "{error}");
    check_int("next", call(&mut env, &unit, "next"), 7);

    assert_limited("func f() { while true {} } func main() { spawn(f); while true {} }");
}

#[test]
fn a_thread_ends_the_run_of_a_main_that_does_not_run() {
    let start = Instant::now();
    for stop in ["sleep", "wait"] {
        assert_limited(&format!(
            "func f() {{ while true {{}} }} func main() {{ spawn(f); {stop}(); }}"
        ));
    }
    assert!(start.elapsed() < Duration::from_secs(30));
}

#[test]
fn code_called_by_native_functions() {
    let endless = "func f() { while true {} }";
    for body in [
        "call_back(f);",
        "isolated(f);",
        "try call_back(f); return 1;",
        "try isolated(f); return 1;",
        "ignore(f); return 1;",
        "while true { try call_back(f); }",
        "while true { ignore(f); }",
    ] {
        assert_limited(&format!("{endless} func main() {{ {body} }}"));
    }
}

#[test]
fn a_run_inside_another_does_not_renew_the_limit() {
    for call in ["call_back", "isolated"] {
        assert_limited(&format!(
            "func f() {{ for (var i = 0; i < 100; i++) {{}} }}
             func main() {{ while true {{ {call}(f); }} }}"
        ));
    }
}

#[test]
fn an_error_hidden_by_a_native_main() {
    let (mut env, unit) = load("func f() { while true {} }");
    env.set_max_steps(Some(LIMIT));
    let f = unit
        .get_global_ptr(env.ensure_pooled_name_ptr("f".into()))
        .expect("f");
    let FireCell::Reference(f) = env.resolve_cell(&FireCell::Reference(f)) else {
        panic!("a function")
    };
    let hide = FireFunction::new_native(move |ctx| {
        let unit = ctx.unit().clone();
        let _ = ctx.env_mut().run_isolated(f, &unit);
        Ok(nil())
    });
    let hide = env.create_heap_value(FireValue::Box(FireBox::Function(hide)));

    let error = env.run_isolated(hide, &unit).expect_err("the limit");
    assert!(error.is_step_limit(), "{error}");
    check_int("next", call(&mut env, &unit, "next"), 7);
}

// ---------------------------------------------------------------- the count

/// The fewest steps `name` runs with.
fn steps_of(env: &mut FireEnv, unit: &FireUnit, name: &str) -> u64 {
    let (mut fails, mut works) = (0, LIMIT);
    while works - fails > 1 {
        let steps = (fails + works) / 2;
        env.set_max_steps(Some(steps));
        match call(env, unit, name) {
            Ok(_) => works = steps,
            Err(e) if e.is_step_limit() => fails = steps,
            Err(e) => panic!("{e}"),
        }
    }
    works
}

#[test]
fn every_run_has_the_whole_limit() {
    let (mut env, unit) = load("func main() { for (var i = 0; i < 50; i++) {} return 1; }");
    let steps = steps_of(&mut env, &unit, "main");
    assert!(steps > 100, "{steps}");

    env.set_max_steps(Some(steps));
    for _ in 0..20 {
        check_int("main", call(&mut env, &unit, "main"), 1);
    }
}

#[test]
fn without_a_limit_a_long_run_ends() {
    let (mut env, unit) = load("func main() { for (var i = 0; i < 100000; i++) {} return 1; }");
    check_int("main", call(&mut env, &unit, "main"), 1);

    env.set_max_steps(Some(LIMIT));
    assert!(call(&mut env, &unit, "main").is_err());
    env.set_max_steps(None);
    check_int("main", call(&mut env, &unit, "main"), 1);
}

// ---------------------------------------------------------------- the error

#[test]
fn the_error_has_the_position_and_the_calls() {
    let (_, error) = assert_limited("func f() {\n while true {} }\nfunc main() {\n f(); }");
    let FireError::PositionedError { error, position } = error else {
        panic!("a position")
    };
    assert_eq!(position.line, 4);
    let FireError::PositionedError { error, position } = *error else {
        panic!("a position")
    };
    assert_eq!(position.line, 2);
    assert!(matches!(*error, FireError::StepLimit), "{error}");
}

#[test]
fn other_errors_are_not_the_limit() {
    let (mut env, unit) = load("func main() { return 1 / 0; }");
    env.set_max_steps(Some(LIMIT));
    let error = call(&mut env, &unit, "main").expect_err("an error");
    assert!(!error.is_step_limit(), "{error}");
}

#[test]
fn the_other_threads_fail_too() {
    let (env, _) = assert_limited("func f() { sleep(); } func main() { spawn(f); while true {} }");
    let sleeping = env.heap().iter().filter(|(_, slot)| {
        matches!(&slot.value, FireValue::Box(FireBox::Thread(thread))
            if matches!(thread.state, FireThreadState::Sleeping(_)))
    });
    assert_eq!(sleeping.count(), 0);
}

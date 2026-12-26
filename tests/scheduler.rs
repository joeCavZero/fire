//! How threads take turns: many instructions at a time, unless they give the
//! turn away.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use fire::core::*;

/// Runs `main` with `spawn(f)`, `yield_now()`, `sleep(ms)` and `log(n)`;
/// gives what was logged. The limit of steps ends a test that would hang.
fn run(source: &str) -> Vec<isize> {
    let mut env = FireEnv::new();
    let mut unit = FireUnit::library();
    let logged = Rc::new(RefCell::new(Vec::new()));
    let nil = || FireBinded::Mutable(FireCell::Nil);

    unit.register_immutable_native_function(&mut env, "spawn", move |ctx| {
        let Some(FireCell::Reference(function)) = ctx.get_arg_cell(0).map(|cell| cell.value())
        else {
            panic!("expected a function");
        };
        let (function, running) = (*function, FireThreadState::Running);
        ctx.env_mut().create_thread(function, 0, vec![], running);
        Ok(nil())
    })
    .expect("registered");
    unit.register_immutable_native_function(&mut env, "yield_now", move |ctx| {
        ctx.yield_now()?;
        Ok(nil())
    })
    .expect("registered");
    unit.register_immutable_native_function(&mut env, "sleep", move |ctx| {
        let until = FireInstant::now() + Duration::from_millis(int(ctx) as u64);
        ctx.set_current_thread_state(FireThreadState::Sleeping(until))?;
        Ok(nil())
    })
    .expect("registered");
    let log = logged.clone();
    unit.register_immutable_native_function(&mut env, "log", move |ctx| {
        log.borrow_mut().push(int(ctx));
        Ok(nil())
    })
    .expect("registered");

    let program = env
        .load_program_from_source_using(source, &unit, 0)
        .unwrap_or_else(|e| panic!("{source}: {e}"));
    env.set_max_steps(Some(50_000_000));
    env.run(program.init().expect("init"), &program)
        .expect("program init");
    if let Err(e) = env.run_global_function("main", &program, vec![]) {
        panic!("{source}: {e}");
    }

    logged.take()
}

fn int(ctx: &FireNativeFunctionCallContext) -> isize {
    match ctx.get_arg_cell(0).map(|cell| cell.value()) {
        Some(FireCell::Int(value)) => *value,
        other => panic!("expected an int, got {:?}", other),
    }
}

#[test]
fn threads_that_never_yield_go_on_together() {
    // Neither goes on for long without what the other one does.
    run("var a = 0;
         var b = 0;
         func other() { while true { if b <= a { b++; } } }
         func main() {
             spawn(other);
             while a < 1000 { if a <= b { a++; } }
         }");
}

#[test]
fn a_thread_wakes_while_another_runs_a_long_loop() {
    let logged = run("var awake = false;
         func sleeper() { sleep(20); log(1); awake = true; }
         func main() { spawn(sleeper); while !awake {} log(2); }");
    assert_eq!(logged, [1, 2]);
}

#[test]
fn yield_gives_the_turn_away_at_once() {
    let logged = run("var done = 0;
         func turns(n) { for (var i = 0; i < 50; i++) { log(n); yield_now(); } done++; }
         func other() { turns(2); }
         func main() { spawn(other); yield_now(); turns(1); while done < 2 {} }");
    assert_eq!(logged.len(), 100);

    // Who starts depends on the order of the threads; after that they alternate.
    let both = logged
        .iter()
        .position(|n| *n != logged[0])
        .expect("two threads");
    let together = &logged[both..logged.len() - both];
    assert!(
        together.windows(2).all(|pair| pair[0] != pair[1]),
        "{logged:?}"
    );
}

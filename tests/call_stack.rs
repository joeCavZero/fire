//! The limit of calls in progress, and the calls an error that leaves a thread
//! names.

use fire::core::*;

/// `call_back(f, args...)` calls `f` with `call_function_sync`; `spawn(f)`
/// starts a thread and `result(t)` gives its result once it is done.
fn host_unit(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();
    unit.register_immutable_native_function(env, "call_back", |ctx| {
        let callable = ctx.get_arg_cell(0).cloned().expect("a function");
        let args = (1..ctx.args_len())
            .filter_map(|index| ctx.get_arg_cell(index).cloned())
            .collect();
        let thread = ctx.thread();
        let unit = ctx.unit().clone();
        call_function_sync(ctx.env_mut(), thread, &unit, callable, args)
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "fail", |_ctx| {
        Err(FireError::InvalidState("fail".to_string()))
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "spawn", |ctx| {
        let Some(FireCell::Reference(function)) = ctx.get_arg_cell(0).map(|c| c.value().clone())
        else {
            return Err(FireError::ExpectedFunction);
        };
        let thread = ctx
            .env_mut()
            .create_thread(function, 0, vec![], FireThreadState::Running);
        Ok(FireBinded::Mutable(FireCell::Reference(thread)))
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "result", |ctx| {
        let Some(FireCell::Reference(ptr)) = ctx.get_arg_cell(0).map(|c| c.value().clone()) else {
            return Err(FireError::ExpectedThread);
        };
        match ctx.get_value(ptr) {
            Some(FireValue::Box(FireBox::Thread(thread))) => match &thread.result {
                FireThreadResult::Returned(value) => return Ok(value.clone()),
                FireThreadResult::Failed(e) => return Err((**e).clone()),
                FireThreadResult::Pending => {}
            },
            _ => return Err(FireError::ExpectedThread),
        }
        ctx.wait_for_thread(ptr)?;
        Ok(FireBinded::Mutable(FireCell::Nil))
    })
    .expect("registered");
    unit
}

fn run_with(env: &mut FireEnv, source: &str) -> Result<FireCell, FireError> {
    let unit = host_unit(env);
    let program = env.load_program_from_source_using(source, &unit, 0)?;
    env.run(program.require_init()?, &program)?;
    env.run_global_function("main", &program, vec![])
        .map(|cell| cell.value().clone())
}

fn run(source: &str) -> Result<FireCell, FireError> {
    run_with(&mut FireEnv::new(), source)
}

fn assert_int(source: &str, expected: isize) {
    match run(source) {
        Ok(FireCell::Int(value)) => assert_eq!(value, expected, "{}", source),
        other => panic!("expected {} from {:?}, got {:?}", expected, source, other),
    }
}

/// The error at the bottom, the first one of each stack.
fn cause(error: &FireError) -> &FireError {
    match error {
        FireError::PositionedError { error, .. } => cause(error),
        FireError::Stack(errors) => cause(&errors[0]),
        other => other,
    }
}

/// The lines around the cause, innermost first.
fn lines(error: &FireError) -> Vec<usize> {
    match error {
        FireError::PositionedError { error, position } => {
            let mut lines = lines(error);
            lines.push(position.line);
            lines
        }
        FireError::Stack(errors) => lines(&errors[0]),
        _ => vec![],
    }
}

fn assert_lines(source: &str, expected: &[usize]) {
    match run(source) {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", source, value),
        Err(e) => assert_eq!(lines(&e), expected, "{}: {}", source, e),
    }
}

// ---------------------------------------------------------------- the limit

const FOREVER: &str = "func f(n) { return f(n + 1); }\n";

#[test]
fn endless_recursion_is_a_stack_overflow() {
    let error = run(&format!("{} func main() {{ return f(0); }}", FOREVER)).expect_err("fails");
    assert!(
        matches!(cause(&error), FireError::StackOverflow),
        "{}",
        error
    );
    // The instruction that failed and the 50 innermost calls.
    assert_eq!(lines(&error).len(), 51);
}

#[test]
fn try_handles_a_stack_overflow_and_the_thread_goes_on() {
    assert_int(
        &format!(
            "{} func sum(n) {{ if n == 0 {{ return 0; }} return n + sum(n - 1); }}
             func main() {{
                 var a = try f(0) else 7;
                 var b = try f(0) else 8;
                 return a * 100000 + b * 10000 + sum(100);
             }}",
            FOREVER
        ),
        785050,
    );
    assert_int(
        &format!(
            "{} func main() {{ return try call_back(f, 0) else 5; }}",
            FOREVER
        ),
        5,
    );
}

#[test]
fn the_limit_is_configurable_and_exact() {
    // `main` and `depth(n)`, ..., `depth(0)`: n + 2 calls in progress.
    let source = |n: usize| {
        format!(
            "func depth(n) {{ if n == 0 {{ return 0; }} return depth(n - 1); }}
             func main() {{ return depth({}); }}",
            n
        )
    };
    let run_limited = |n: usize| {
        let mut env = FireEnv::new();
        env.set_max_frames(20);
        run_with(&mut env, &source(n))
    };

    assert!(matches!(run_limited(18), Ok(FireCell::Int(0))));
    let error = run_limited(19).expect_err("one call too many");
    assert!(
        matches!(cause(&error), FireError::StackOverflow),
        "{}",
        error
    );

    // The default is 10 thousand.
    assert!(matches!(run(&source(9_998)), Ok(FireCell::Int(0))));
    assert!(run(&source(9_999)).is_err());
}

#[test]
fn operations_count_too() {
    let source = "oper again(a, b) { return a again b; }
                  func main() { return CALL; }";
    let error = run(&source.replace("CALL", "1 again 2")).expect_err("fails");
    assert!(
        matches!(cause(&error), FireError::StackOverflow),
        "{}",
        error
    );
    assert_int(&source.replace("CALL", "try 1 again 2 else 6"), 6);
}

// ---------------------------------------------------------------- who called

#[test]
fn plain_calls() {
    let source = "func a() {
        return 1 / 0;
    }
    func b() {
        return a();
    }
    func main() {
        return b();
    }";
    assert_lines(source, &[2, 5, 8]);

    let error = run(source).expect_err("fails");
    assert!(
        matches!(cause(&error), FireError::DivisionByZero(_)),
        "{}",
        error
    );
}

#[test]
fn methods_and_operations() {
    assert_lines(
        "type P { func f(self) {
                return 1 / 0;
            }
        }
        func main() {
            var p = P:{};
            return p.f();
        }",
        &[2, 7],
    );
    assert_lines(
        "oper div(a, b) {
            return a / b;
        }
        func main() {
            return 1 div 0;
        }",
        &[2, 5],
    );
}

#[test]
fn a_native_function_that_fails() {
    // Its position is the call, which is also the position of its frame.
    assert_lines(
        "func a() {
            return fail();
        }
        func main() {
            return a();
        }",
        &[2, 2, 5],
    );
}

#[test]
fn across_call_function_sync() {
    assert_lines(
        "func a() {
            return 1 / 0;
        }
        func b() {
            return a();
        }
        func c() {
            return call_back(b);
        }
        func main() {
            return c();
        }",
        // a, called by b, called by native code; then call_back, c.
        &[2, 5, 8, 8, 11],
    );
}

#[test]
fn across_a_thread() {
    assert_lines(
        "func a() {
            return 1 / 0;
        }
        func work() {
            return a();
        }
        func main() {
            var t = spawn(work);
            return result(t);
        }",
        &[2, 5, 9, 9],
    );
}

#[test]
fn calls_that_returned_or_were_handled_are_not_named() {
    assert_lines(
        "func ok() { return 1; }
        func bad() { return 1 / 0; }
        func main() {
            var x = ok() + (try bad() else 1);
            return x / 0;
        }",
        &[5],
    );
}

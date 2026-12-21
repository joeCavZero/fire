//! A native function that calls Fire code back (`call_function_sync`): an
//! error in the nested call unwinds only its own frames and comes back to the
//! native function as a normal error, so a `try` around the native call
//! handles it and the program goes on with an intact stack.

use fire::core::*;

/// `call_back(f, args...)` runs `f(args...)` and propagates its error;
/// `call_or(f, fallback)` runs `f()` and returns `fallback` if it fails.
fn reentrant_unit(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();

    unit.register_immutable_native_function(env, "call_back", |ctx| {
        let callable = match ctx.get_arg_cell(0).cloned() {
            Some(callable) => callable,
            None => return Err(FireError::InvalidState("call_back: no function".into())),
        };

        let mut args = Vec::new();
        for index in 1..ctx.args_len() {
            if let Some(arg) = ctx.get_arg_cell(index).cloned() {
                args.push(arg);
            }
        }

        let thread = ctx.thread();
        let unit = ctx.unit().clone();

        call_function_sync(ctx.env_mut(), thread, &unit, callable, args)
    })
    .expect("register call_back");

    unit.register_immutable_native_function(env, "call_or", |ctx| {
        let callable = match ctx.get_arg_cell(0).cloned() {
            Some(callable) => callable,
            None => return Err(FireError::InvalidState("call_or: no function".into())),
        };
        let fallback = match ctx.get_arg_cell(1).cloned() {
            Some(fallback) => fallback,
            None => FireBinded::Mutable(FireCell::Nil),
        };

        let thread = ctx.thread();
        let unit = ctx.unit().clone();

        match call_function_sync(ctx.env_mut(), thread, &unit, callable, vec![]) {
            Ok(result) => Ok(result),
            Err(_) => Ok(fallback),
        }
    })
    .expect("register call_or");

    unit
}

const HELPERS: &str = "
    func boom() { return 1 / 0; }
    func ok(n) { return n * 2; }
";

fn run(main: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = reentrant_unit(&mut env);
    let source = format!("{} {}", HELPERS, main);
    let program = env.load_program_from_source_using(&source, &unit, 0)?;
    env.run(program.require_init()?, &program)?;
    env.run_global_function("main", &program, vec![])
        .map(|cell| cell.value().clone())
}

fn run_int(main: &str) -> isize {
    match run(main) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", main, other),
    }
}

fn assert_division_by_zero(main: &str) {
    match run(main) {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", main, value),
        Err(e) => {
            let text = format!("{:?}", e);
            assert!(text.contains("DivisionByZero"), "{}", text);
        }
    }
}

#[test]
fn successful_callback_still_works() {
    assert_eq!(run_int("func main() { return call_back(ok, 21); }"), 42);
}

#[test]
fn failing_callback_without_try_is_an_error() {
    assert_division_by_zero("func main() { return call_back(boom); }");
    assert_division_by_zero("func main() { var x = 1 + call_back(boom); return x; }");
}

#[test]
fn try_around_the_native_call_takes_the_else() {
    assert_eq!(
        run_int("func main() { return try call_back(boom) else 7; }"),
        7
    );
    // Without else, the failed try is nil.
    assert_eq!(
        run_int("func main() { var r = try call_back(boom); if r == nil { return 1; } return 0; }"),
        1
    );
}

#[test]
fn program_goes_on_with_an_intact_stack() {
    assert_eq!(
        run_int(
            "func main() {
                var a = try call_back(boom) else 7;
                var b = call_back(ok, 2);
                var v = [1, try call_back(boom) else 2, call_back(ok, 3), 4];
                return a * 1000 + b * 100 + v[0] + v[1] + v[2] + v[3];
            }"
        ),
        7000 + 400 + 1 + 2 + 6 + 4
    );
}

#[test]
fn repeated_failures_do_not_leak_frames_or_values() {
    assert_eq!(
        run_int(
            "func main() {
                var s = 0;
                for (var i = 0; i < 200; i++) {
                    s += try call_back(boom) else 1;
                    s += call_or(boom, 2);
                }
                return s + call_back(ok, 5);
            }"
        ),
        200 * 3 + 10
    );
}

#[test]
fn native_function_can_handle_the_error_itself() {
    assert_eq!(run_int("func main() { return call_or(boom, 9); }"), 9);
    assert_eq!(
        run_int("func main() { return call_or(boom, 9) + call_back(ok, 1) * 10; }"),
        29
    );
}

#[test]
fn try_inside_the_called_code_is_handled_there() {
    assert_eq!(
        run_int(
            "func inner() { return try boom() else 5; }
             func main() { return call_back(inner) + 1; }"
        ),
        6
    );
}

#[test]
fn nested_levels_unwind_to_the_nearest_try() {
    let levels = "
        func level3() { return boom(); }
        func level2() { return call_back(level3); }
        func level1() { return call_back(level2); }
    ";

    // No try anywhere: the error reaches the top.
    assert_division_by_zero(&format!(
        "{} func main() {{ return call_back(level1); }}",
        levels
    ));

    // A try at the outermost call.
    assert_eq!(
        run_int(&format!(
            "{} func main() {{ return try call_back(level1) else -1; }}",
            levels
        )),
        -1
    );

    // A try in the middle level handles it; the outer levels see a value.
    assert_eq!(
        run_int(
            "func level3() { return boom(); }
             func level2() { return try call_back(level3) else 20; }
             func level1() { return call_back(level2) + 1; }
             func main() { return call_back(level1) + 100; }"
        ),
        121
    );

    // A native function in the middle swallows it.
    assert_eq!(
        run_int(
            "func level3() { return boom(); }
             func level2() { return call_or(level3, 30); }
             func level1() { return call_back(level2) + 1; }
             func main() { return try call_back(level1) else -1; }"
        ),
        31
    );
}

#[test]
fn many_levels_deep() {
    // f(n) re-enters through the native function n times before failing.
    assert_eq!(
        run_int(
            "func f(n) { if n == 0 { return boom(); } return call_back(f, n - 1) + 1; }
             func main() {
                 var a = try f(10) else -5;
                 var b = try call_back(f, 25) else -6;
                 return a * 100 + b + call_back(ok, 1);
             }"
        ),
        -500 - 6 + 2
    );
}

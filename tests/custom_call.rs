//! The custom call hook (`FireUnit::register_custom_call`): calling a value
//! that is not a function asks the hook for the function to run, and that
//! function gets the called value first, then the call's arguments.

use fire::core::*;

/// The hook used by these tests: a custom type resolves to its `make` field
/// and an object to its `call` field.
fn hooked_unit(env: &mut FireEnv) -> FireUnit {
    let make = env.ensure_pooled_name_ptr("make".to_string());
    let call = env.ensure_pooled_name_ptr("call".to_string());

    let mut unit = FireUnit::library();

    unit.register_custom_call(move |ctx| {
        let ptr = match ctx.get_arg_cell(0).map(|cell| cell.value().clone()) {
            Some(FireCell::Reference(ptr)) => ptr,
            _ => {
                return Err(FireError::CannotCallValue(
                    "test hook: not a reference".into(),
                ));
            }
        };

        let field = match ctx.get_value(ptr) {
            Some(FireValue::Box(FireBox::Type(FireType::Custom(custom)))) => {
                custom.fields.get(&make).cloned()
            }
            Some(FireValue::Box(FireBox::Object(object))) => object.fields.get(&call).cloned(),
            _ => None,
        };

        match field {
            Some(field) => Ok(field),
            None => Err(FireError::CannotCallValue(
                "test hook: nothing to call".into(),
            )),
        }
    })
    .expect("register hook");

    unit
}

fn run_with(env: &mut FireEnv, unit: &FireUnit, source: &str) -> Result<FireCell, FireError> {
    let program = env.load_program_from_source_using(source, unit, 0)?;
    env.run(program.require_init()?, &program)?;
    env.run_global_function("main", &program, vec![])
        .map(|cell| cell.value().clone())
}

fn run(source: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = hooked_unit(&mut env);

    run_with(&mut env, &unit, source)
}

fn run_int(source: &str) -> isize {
    match run(source) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", source, other),
    }
}

fn assert_error(result: Result<FireCell, FireError>, needle: &str) {
    match result {
        Ok(value) => panic!("expected an error with {:?}, got {:?}", needle, value),
        Err(e) => {
            let text = format!("{:?}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

const P: &str = "type P { var x: int; func make(self, v) { return self:{x = v}; } }";

#[test]
fn calling_a_type_passes_the_type() {
    assert_eq!(run_int(&format!("{P} func main() {{ return P(5).x; }}")), 5);
}

#[test]
fn the_called_type_is_the_super_type_when_inherited() {
    // `Q` inherits `make` from `P`; `self` is `Q`, so the object has `y`.
    assert_eq!(
        run_int(&format!(
            "{P} type Q : P {{ var y = 7; }} func main() {{ var q = Q(5); return q.x + q.y; }}"
        )),
        12
    );
}

#[test]
fn calling_an_object_still_passes_the_object() {
    assert_eq!(
        run_int(
            "type C { var base: int; func call(self, v) { return self.base + v; } }
             func main() { var c = C:{base = 10}; return c(5); }"
        ),
        15
    );
}

#[test]
fn argument_count_includes_the_called_value() {
    // A variadic function sees every argument: the type and the three passed.
    assert_eq!(
        run_int(
            "type P { func make(all...) { var n = 0; for each i, v in all { n++; } return n; } }
             func main() { return P(1, 2, 3); }"
        ),
        4
    );
    assert_eq!(
        run_int(
            "type P { func make(self, a, b, c) { return a * 100 + b * 10 + c; } }
             func main() { return P(1, 2, 3); }"
        ),
        123
    );
}

#[test]
fn try_and_spread_calls_pass_the_called_value() {
    assert_eq!(
        run_int(&format!(
            "{P} func main() {{ var p = try P(4) else nil; return p.x; }}"
        )),
        4
    );
    assert_eq!(
        run_int(
            "type P { var x: int; func make(self, a, b) { return self:{x = a + b}; } }
             func main() { var args = [1, 2]; return P(args...).x; }"
        ),
        3
    );
    assert_eq!(
        run_int(
            "type P { func make(all...) { var n = 0; for each i, v in all { n++; } return n; } }
             func main() { var args = [2, 3]; return P(1, args...); }"
        ),
        4
    );
    assert_eq!(
        run_int(
            "type P { var x: int; func make(self, a, b) { return self:{x = a + b}; } }
             func main() { var args = [2]; var p = try P(1, args...) else nil; return p.x; }"
        ),
        3
    );
}

#[test]
fn without_a_hook_values_are_not_callable() {
    let mut env = FireEnv::new();
    let unit = FireUnit::library();

    assert_error(
        run_with(
            &mut env,
            &unit,
            &format!("{P} func main() {{ return P(1); }}"),
        ),
        "value is not callable",
    );
}

#[test]
fn hook_errors_are_reported() {
    assert_error(
        run("type T { var x: int; } func main() { return T(1); }"),
        "test hook: nothing to call",
    );
    assert_error(
        run("type T { var x: int; } func main() { return T(1); }"),
        "custom call resolution failed",
    );
}

#[test]
fn hook_returning_a_non_function_fails() {
    assert_error(
        run("type T { var make = [1]; } func main() { return T(1); }"),
        "custom call expected function",
    );
}

#[test]
fn call_function_sync_passes_the_called_value() {
    let mut env = FireEnv::new();
    let mut unit = hooked_unit(&mut env);

    // `invoke(v, a)` calls `v(a)` from native code.
    unit.register_immutable_native_function(&mut env, "invoke", |ctx| {
        let callable = ctx.get_arg_cell(0).cloned().expect("callable");
        let arg = ctx.get_arg_cell(1).cloned().expect("argument");
        let thread = ctx.thread();
        let unit = ctx.unit().clone();

        call_function_sync(ctx.env_mut(), thread, &unit, callable, vec![arg])
    })
    .expect("register invoke");

    match run_with(
        &mut env,
        &unit,
        &format!(
            "{P} type Q : P {{ var y = 7; }} func main() {{ var q = invoke(Q, 5); return q.x + q.y; }}"
        ),
    ) {
        Ok(FireCell::Int(value)) => assert_eq!(value, 12),
        other => panic!("expected 12, got {:?}", other),
    }
}

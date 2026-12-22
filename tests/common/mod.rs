//! A host that exposes `FireEnv::freeze` and `FireEnv::is_frozen` to Fire code
//! as the functions `freeze(x)` (returns `x`) and `is_frozen(x)`: the core has
//! no syntax or method for them.
#![allow(dead_code)]

use fire::core::*;

pub const CONST_FIELD: &str = "CannotMutateImmutable";

pub const STRING: &str = "strings are immutable: build a new one with '..'";

pub fn frozen(kind: &str) -> String {
    format!("cannot modify a frozen {}", kind)
}

pub fn add_freeze(env: &mut FireEnv, unit: &mut FireUnit) {
    unit.register_immutable_native_function(env, "freeze", |ctx| {
        let cell = ctx.get_arg_cell(0).expect("an argument").clone();
        ctx.env_mut().freeze(cell.value())?;
        Ok(cell)
    })
    .expect("register freeze");

    unit.register_immutable_native_function(env, "is_frozen", |ctx| {
        let cell = ctx.get_arg_cell(0).expect("an argument").clone();
        let frozen = ctx.env().is_frozen(cell.value());
        Ok(FireBinded::Mutable(FireCell::Bool(frozen)))
    })
    .expect("register is_frozen");
}

pub fn freeze_unit(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();
    add_freeze(env, &mut unit);
    unit
}

pub fn run(body: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = freeze_unit(&mut env);
    let source = format!("return func() {{ {} }};", body);

    env.run_function_from_source_using(&source, &unit, vec![], 0)
        .map(|cell| cell.value().clone())
}

pub fn run_program(source: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let library = freeze_unit(&mut env);
    let unit = env.load_program_from_source_using(source, &library, 0)?;
    env.run(unit.init().expect("program init"), &unit)?;

    env.run_global_function("main", &unit, vec![])
        .map(|cell| cell.value().clone())
}

pub fn check_int(source: &str, result: Result<FireCell, FireError>, expected: isize) {
    match result {
        Ok(FireCell::Int(value)) => assert_eq!(value, expected, "{}", source),
        other => panic!("expected {} from {:?}, got {:?}", expected, source, other),
    }
}

pub fn check_error(source: &str, result: Result<FireCell, FireError>, needle: &str) {
    match result {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", source, value),
        Err(e) => {
            let text = format!("{}", e);
            assert!(text.contains(needle), "{}: {}", source, text);
            assert_eq!(
                e.is_frozen_value(),
                needle.contains("frozen") || needle == STRING,
                "{}",
                source
            );
        }
    }
}

pub fn assert_int(body: &str, expected: isize) {
    check_int(body, run(body), expected);
}

pub fn assert_error(body: &str, needle: &str) {
    check_error(body, run(body), needle);
}

/// The value cannot change because it is frozen.
pub fn assert_frozen(body: &str, kind: &str) {
    assert_error(body, &frozen(kind));
}

/// The field or member cannot be reassigned because it is declared const.
pub fn assert_const_field(body: &str) {
    assert_error(body, CONST_FIELD);
}

/// The name cannot be reassigned because it is declared const.
pub fn assert_const_name(body: &str) {
    assert_error(body, "it is declared const");
}

pub fn assert_program_int(source: &str, expected: isize) {
    check_int(source, run_program(source), expected);
}

pub fn assert_program_error(source: &str, needle: &str) {
    check_error(source, run_program(source), needle);
}

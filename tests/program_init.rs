//! Program mode initializes `func` / `oper` first, then `type` / `mod` in
//! source order, then `var` / `const` in source order. Reading a `var` /
//! `const` before its initializer ran is an error naming it.

use fire::core::*;

fn run_program(source: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = env.load_program_from_source(source, 0)?;
    env.run(unit.init().expect("program init function"), &unit)?;
    env.run_global_function("main", &unit, vec![])
        .map(|cell| cell.value().clone())
}

fn program_int(source: &str) -> isize {
    match run_program(source) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", source, other),
    }
}

fn assert_used_before_initialized(source: &str, name: &str) {
    let text = match run_program(source) {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", source, value),
        Err(e) => format!("{:?}", e),
    };

    assert!(text.contains("UsedBeforeInitialized"), "{}", text);
    assert!(
        text.contains(&format!("'{}' is used before it is initialized", name)),
        "{}",
        text
    );
    assert!(!text.contains("not callable"), "{}", text);
}

#[test]
fn var_can_call_a_function_declared_below() {
    assert_eq!(
        program_int("var x = f(); func f() { return 4; } func main() { return x; }"),
        4
    );
    assert_eq!(
        program_int("const x = f(2); func f(n) { return n * 10; } func main() { return x; }"),
        20
    );
}

#[test]
fn var_can_use_an_operation_type_and_module_declared_below() {
    assert_eq!(
        program_int(
            "var x = 3 plus 4; oper plus(a, b) { return a + b; } func main() { return x; }"
        ),
        7
    );
    assert_eq!(
        program_int("var p = P:{a = 5}; type P { var a; } func main() { return p.a; }"),
        5
    );
    assert_eq!(
        program_int("var x = m:k * 2; mod m { const k = 21; } func main() { return x; }"),
        42
    );
}

#[test]
fn modules_and_types_can_call_functions_declared_below() {
    assert_eq!(
        program_int("mod m { var a = f(); } func f() { return 3; } func main() { return m:a; }"),
        3
    );
    assert_eq!(
        program_int(
            "type P { var a = f(); } func f() { return 8; } func main() { return P:{}.a; }"
        ),
        8
    );
}

#[test]
fn vars_are_initialized_in_source_order() {
    assert_eq!(
        program_int("var a = 1; var b = a + 1; var c = b * 10; func main() { return c; }"),
        20
    );
    assert_eq!(
        program_int(
            "var log = [0]; var a = f(1); var b = f(2); func f(n) { log[0] = log[0] * 10 + n; return n; } func main() { return log[0]; }"
        ),
        12
    );
}

#[test]
fn var_using_a_var_declared_below_is_a_clear_error() {
    assert_used_before_initialized("var x = y; var y = 1; func main() { return x; }", "y");
    assert_used_before_initialized("var x = y + 1; const y = 1; func main() { return x; }", "y");
    // Indirectly, through a function called by the initializer.
    assert_used_before_initialized(
        "var x = f(); func f() { return y; } var y = 1; func main() { return x; }",
        "y",
    );
    // From a module initializer, which runs before every var.
    assert_used_before_initialized(
        "mod m { var a = y; } var y = 1; func main() { return m:a; }",
        "y",
    );
}

#[test]
fn error_points_at_the_use() {
    let text = match run_program("var x = y;\nvar y = 1;\nfunc main() { return x; }") {
        Ok(value) => panic!("expected an error, got {:?}", value),
        Err(e) => format!("{:?}", e),
    };

    assert!(text.contains("line: 1, column: Some(9)"), "{}", text);
}

#[test]
fn globals_are_normal_after_initialization() {
    // Functions read globals declared anywhere once the initializer has run.
    assert_eq!(
        program_int("func main() { return later; } var later = 9;"),
        9
    );
    // Assigning a var before its declaration runs initializes it; its own
    // declaration then overwrites it.
    assert_eq!(
        program_int(
            "var x = f(); func f() { y = 5; return y; } var y = 1; func main() { return x * 10 + y; }"
        ),
        51
    );
}

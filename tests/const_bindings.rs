//! Declarations (`var` and `const`) always create a new binding (`BindLocal`),
//! so a `const` declared inside a loop body works on every iteration.
//! Assignment (`StoreLocal`) still refuses to change a const.

use fire::core::*;

fn run(body: &str) -> Result<FireCell, FireError> {
    let source = format!("return func() {{ {} }};", body);
    FireEnv::new()
        .run_function_from_source(&source, vec![], 0)
        .map(|cell| cell.value().clone())
}

fn run_int(body: &str) -> isize {
    match run(body) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", body, other),
    }
}

fn assert_const_error(body: &str) {
    match run(body) {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", body, value),
        Err(e) => {
            let text = format!("{:?}", e);
            assert!(text.contains("CannotMutateImmutable"), "{}", text);
        }
    }
}

// ---------------------------------------------------------------- loops

#[test]
fn const_in_classic_for() {
    assert_eq!(
        run_int("var s = 0; for (var i = 0; i < 5; i++) { const c = i * 2; s += c; } return s;"),
        20
    );
}

#[test]
fn const_in_for_each() {
    assert_eq!(
        run_int("var s = 0; for each v in [1, 2, 3, 4] { const c = v * 10; s += c; } return s;"),
        100
    );
    assert_eq!(
        run_int(
            r#"var s = 0;
               for each k, v in {"a" = 1, "b" = 2, "c" = 3} { const doubled = v * 2; s += doubled; }
               return s;"#
        ),
        12
    );
}

#[test]
fn const_in_while_and_loop() {
    assert_eq!(
        run_int("var i = 0; var s = 0; while i < 4 { const c = i; s += c; i++; } return s;"),
        6
    );
    assert_eq!(
        run_int(
            "var i = 0; var s = 0;
             loop { const c = i * 3; s += c; i++; if i == 3 { break; } }
             return s;"
        ),
        9
    );
}

#[test]
fn several_consts_and_kinds_in_a_loop() {
    assert_eq!(
        run_int(
            "var s = 0;
             for (var i = 0; i < 3; i++) {
                 const a, b = i, i * 10;
                 const v = [a, b];
                 const f = func(x) { return x + 1; };
                 s += f(v[0]) + v[1];
             }
             return s;"
        ),
        36
    );
}

#[test]
fn const_with_continue_and_break() {
    assert_eq!(
        run_int(
            "var s = 0;
             for each v in [1, 2, 3, 4, 5] {
                 const c = v;
                 if c == 2 { continue; }
                 if c == 5 { break; }
                 s += c;
             }
             return s;"
        ),
        8
    );
}

#[test]
fn const_in_nested_loops() {
    assert_eq!(
        run_int(
            "var s = 0;
             for each a in [1, 2, 3] {
                 const outer = a * 100;
                 var j = 0;
                 while j < 2 {
                     const inner = j;
                     for (var k = 0; k < 2; k++) {
                         const deepest = k;
                         s += outer + inner + deepest;
                     }
                     j++;
                 }
             }
             return s;"
        ),
        2412
    );
}

#[test]
fn const_in_function_called_many_times() {
    let body = "
        var f = func(x) {
            const c = x * 2;
            var s = 0;
            for (var i = 0; i < 3; i++) { const t = c + i; s += t; }
            return s;
        };
        return f(1) + f(2) + f(3);
    ";
    assert_eq!(run_int(body), 45);
}

#[test]
fn const_in_program_function_called_many_times() {
    let source = "
        func sum(xs) {
            var s = 0;
            for each x in xs { const c = x; s += c; }
            return s;
        }

        func main() {
            var total = 0;
            for (var i = 0; i < 3; i++) { const part = sum([i, i]); total += part; }
            return total;
        }
    ";

    let mut env = FireEnv::new();
    let unit = env
        .load_program_from_source(source, 0)
        .expect("program should compile");
    env.run(unit.init().unwrap(), &unit).expect("program init");

    for _ in 0..3 {
        match env.run_global_function("main", &unit, vec![]) {
            Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(6)), "{:?}", cell),
            Err(e) => panic!("program failed: {:?}", e),
        }
    }
}

// ---------------------------------------------------------------- slot reuse

#[test]
fn slots_reused_after_a_const_scope() {
    // A later `var` (and its assignments) may reuse the slot of an earlier const.
    assert_eq!(
        run_int("if true { const a = 1; } var b = 2; b = 3; b += 1; return b;"),
        4
    );
    // Hidden temporaries (method calls, multiple assignment) reuse it too.
    assert_eq!(
        run_int(r#"if true { const a = 1; } var m = {"x" = 1}; return m.len();"#),
        1
    );
    assert_eq!(
        run_int("if true { const a, b = 1, 2; } var x, y = 1, 2; x, y = y, x; return x * 10 + y;"),
        21
    );
}

// ---------------------------------------------------------------- const still holds

#[test]
fn reassigning_a_const_is_still_an_error() {
    assert_const_error("const c = 1; c = 2; return c;");
    assert_const_error("const c = 1; c += 2; return c;");
    assert_const_error("const c = 1; c++; return c;");
    assert_const_error("const a, b = 1, 2; a, b = b, a; return a;");
    // Inside a loop, on the first iteration.
    assert_const_error("for each v in [1, 2] { const c = v; c = 3; } return 0;");
    assert_const_error("var i = 0; while i < 2 { const c = i; i++; c = 9; } return 0;");
    // The loop variables of `for each` are const too.
    assert_const_error("for each v in [1, 2] { v = 3; } return 0;");
}

#[test]
fn const_stays_deep() {
    assert_const_error("for (var i = 0; i < 2; i++) { const v = [i]; v[0] = 5; } return 0;");
    assert_const_error(r#"for each x in [1] { const m = {"a" = x}; m["a"] = 2; } return 0;"#);
}

#[test]
fn shadowing_still_works() {
    // Same scope: a new declaration replaces the name.
    assert_eq!(run_int("const c = 1; const c = 2; return c;"), 2);
    assert_eq!(run_int("var x = 1; const x = 5; return x;"), 5);
    // A var that shadows a const can be assigned.
    assert_eq!(run_int("const c = 1; var c = 2; c = 3; return c;"), 3);
    // A const that shadows a var cannot.
    assert_const_error("var c = 1; const c = 2; c = 3; return c;");
    // Inner scope: the outer binding is untouched.
    assert_eq!(
        run_int("const c = 1; var s = 0; if true { const c = 2; s = c; } return s * 10 + c;"),
        21
    );
    assert_eq!(
        run_int(
            "const c = 1; var s = 0; for each v in [5, 6] { const c = v; s += c; } return s + c;"
        ),
        12
    );
}

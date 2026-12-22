//! Declarations (`var` and `const`) always create a new binding (`BindLocal`),
//! so a `const` declared inside a loop body works on every iteration.
//! Assignment still refuses to change a const.
//!
//! Whether a binding can be reassigned depends only on its declaration: `var`
//! and parameters always can, `const` never can. It says nothing about the
//! value: a container held by a const changes like any other, unless it is
//! frozen (see `tests/frozen.rs`).

mod common;

use common::{assert_frozen, run, run_program};
use fire::core::*;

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
            let text = format!("{}", e);
            // Assigning to a const name is a compile error; assigning to a
            // const field or member is a runtime error.
            assert!(
                text.contains("CannotMutateImmutable") || text.contains("it is declared const"),
                "{}",
                text
            );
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
fn const_is_not_deep() {
    assert_eq!(
        run_int(
            "var s = 0; for (var i = 0; i < 2; i++) { const v = [i]; v[0] += 5; s += v[0]; } return s;"
        ),
        11
    );
    assert_eq!(
        run_int(
            r#"var s = 0; for each x in [1] { const m = {"a" = x}; m["a"] = 2; s = m["a"]; } return s;"#
        ),
        2
    );
    assert_frozen(
        "for (var i = 0; i < 2; i++) { const v = freeze([i]); v[0] = 5; } return 0;",
        "vector",
    );
    assert_frozen(
        r#"for each x in [1] { const m = freeze({"a" = x}); m["a"] = 2; } return 0;"#,
        "map",
    );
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

// ------------------------------------------- the binding vs the value

fn program_int(source: &str) -> isize {
    match run_program(source) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", source, other),
    }
}

fn assert_program_const_error(source: &str) {
    match run_program(source) {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", source, value),
        Err(e) => {
            let text = format!("{}", e);
            // Assigning to a const name is a compile error; assigning to a
            // const field or member is a runtime error.
            assert!(
                text.contains("CannotMutateImmutable") || text.contains("it is declared const"),
                "{}",
                text
            );
        }
    }
}

#[test]
fn var_copy_of_a_const_module_member_can_be_reassigned() {
    assert_eq!(
        run_int("mod m { const x = 1; } var a = m:x; a = 3; return a;"),
        3
    );
    assert_eq!(
        run_int("mod m { const x = 1; } var a = m:x; a++; a += 10; return a;"),
        12
    );
    assert_eq!(
        program_int("mod m { const x = 1; } func main() { var a = m:x; a = 3; return a; }"),
        3
    );
    // The member itself is still const.
    assert_const_error("mod m { const x = 1; } m:x = 5; return 0;");
}

#[test]
fn var_copy_of_a_const_vector_item_can_be_reassigned() {
    assert_eq!(run_int("const v = [1]; var a = v[0]; a = 3; return a;"), 3);
    assert_eq!(
        run_int("const v = [1]; var a = v[0]; a = 3; return v[0];"),
        1
    );
}

#[test]
fn var_holding_a_const_container_shares_it() {
    assert_eq!(
        run_int("const v = [1]; var a = v; a = [2]; return a[0];"),
        2
    );
    assert_eq!(
        run_int("const v = [1]; var a = v; a = [2]; a[0] = 7; return a[0] * 10 + v[0];"),
        71
    );
    assert_eq!(
        run_int("const v = [1]; var a = v; a[0] = 5; return v[0];"),
        5
    );
    assert_eq!(
        run_int("const v = [[1]]; var a = v[0]; a[0] = 2; return v[0][0];"),
        2
    );
    assert_frozen(
        "const v = freeze([1]); var a = v; a[0] = 1; return 0;",
        "vector",
    );
    assert_frozen(
        "const v = freeze([[1]]); var a = v[0]; a[0] = 2; return 0;",
        "vector",
    );
    assert_eq!(
        run_int("const v = freeze([1]); var a = v; a = [2]; a[0] = 7; return a[0] * 10 + v[0];"),
        71
    );
    assert_eq!(
        run_int("const v = [[1]]; var a = v[0]; a = [5]; return a[0];"),
        5
    );
}

#[test]
fn parameters_can_always_be_reassigned() {
    assert_eq!(
        run_int("mod m { const x = 1; } var f = func(a) { a = 3; return a; }; return f(m:x);"),
        3
    );
    assert_eq!(
        program_int(
            "mod m { const x = 1; } func f(a) { a = 3; return a; } func main() { return f(m:x); }"
        ),
        3
    );
    assert_eq!(
        run_int("const v = [1]; var f = func(a) { a = [4]; return a[0]; }; return f(v);"),
        4
    );
    // The parameter refers to the same container.
    assert_eq!(
        run_int("const v = [1]; var f = func(a) { a[0] = 4; return 0; }; return f(v) + v[0];"),
        4
    );
    assert_frozen(
        "const v = freeze([1]); var f = func(a) { a[0] = 4; return 0; }; return f(v);",
        "vector",
    );
}

#[test]
fn as_declarations_follow_their_declaration() {
    assert_eq!(
        run_int("mod m { const x = 1; } m:x as y; y = 2; return y;"),
        2
    );
    assert_const_error("mod m { const x = 1; } m:x as const y; y = 2; return y;");
    assert_const_error("var x = 1; x as const y; y = 2; return y;");
    assert_eq!(
        run_int("[1] as const c; var d = c; d = [2]; return d[0];"),
        2
    );
    assert_const_error("[1] as const c; c = [2]; return 0;");
    assert_eq!(
        run_int("[1] as const c; var d = c; d[0] = 2; return c[0];"),
        2
    );
    assert_eq!(run_int("[1] as const c; c[0] = 2; return c[0];"), 2);
    assert_frozen(
        "freeze([1]) as const c; var d = c; d[0] = 2; return 0;",
        "vector",
    );
    assert_frozen("freeze([1]) as const c; c[0] = 2; return 0;", "vector");
}

#[test]
fn const_object_and_const_fields() {
    // A const object: only the name is const.
    assert_eq!(
        run_int("type P { var x; } const o = P:{x = 1}; var a = o.x; a = 5; return a;"),
        5
    );
    assert_const_error("type P { var x; } const o = P:{x = 1}; o = P:{}; return 0;");
    assert_eq!(
        run_int("type P { var x; } const o = P:{x = 1}; var b = o; b.x = 2; return o.x;"),
        2
    );
    assert_frozen(
        "type P { var x; } const o = freeze(P:{x = 1}); var b = o; b.x = 2; return 0;",
        "object",
    );
    assert_eq!(
        run_int(
            "type P { var x; } const o = P:{x = 1}; var b = o; b = P:{x = 3}; b.x = 4; return b.x;"
        ),
        4
    );
    // A const field of a var object.
    assert_eq!(
        run_int("type P { const c = 1; var x; } var o = P:{x = 1}; var a = o.c; a = 9; return a;"),
        9
    );
    assert_const_error("type P { const c = 1; var x; } var o = P:{x = 1}; o.c = 2; return 0;");
}

#[test]
fn const_map() {
    assert_eq!(
        run_int(r#"const m = {"a" = 1}; var a = m["a"]; a = 2; return a;"#),
        2
    );
    assert_eq!(
        run_int(r#"const m = {"a" = 1}; var b = m; b["a"] = 2; return m["a"];"#),
        2
    );
    assert_eq!(
        run_int(r#"const m = {"a" = 1}; var b = m; b.remove("a"); return m.len();"#),
        0
    );
    assert_frozen(
        r#"const m = freeze({"a" = 1}); var b = m; b["a"] = 2; return 0;"#,
        "map",
    );
    assert_frozen(
        r#"const m = freeze({"a" = 1}); var b = m; b.remove("a"); return 0;"#,
        "map",
    );
    assert_eq!(
        run_int(r#"const m = {"a" = 1}; var b = m; b = {"a" = 5}; b["a"] = 6; return b["a"];"#),
        6
    );
}

#[test]
fn const_bindings_still_refuse_assignment() {
    assert_const_error("const c = 1; c = 2; return c;");
    assert_const_error("const c = [1]; c = [2]; return 0;");
    assert_const_error("const c = 1; c++; return c;");
    assert_const_error("const c = 1; c += 1; return c;");
    assert_const_error("const c = 1; if true { c = 2; } return c;");
    assert_const_error("const f = func() { return 1; }; f = 2; return 0;");
    // A const in an inner scope does not affect the outer var.
    assert_eq!(
        run_int("var c = 1; if true { const c = 2; } c = 5; return c;"),
        5
    );
    // Globals in a program.
    assert_eq!(
        program_int("const g = [1]; func main() { var a = g; a = [2]; return a[0]; }"),
        2
    );
    assert_program_const_error("const g = [1]; func main() { g = [3]; return 0; }");
    assert_eq!(
        program_int("const g = [1]; func main() { var a = g; a[0] = 3; return g[0]; }"),
        3
    );
    assert_program_const_error("const g = freeze([1]); func main() { g = [3]; return 0; }");
    common::assert_program_error(
        "const g = freeze([1]); func main() { var a = g; a[0] = 3; return 0; }",
        &common::frozen("vector"),
    );
}

#[test]
fn const_assignment_error_names_the_binding() {
    match run("const total = 1; total = 2; return 0;") {
        Ok(value) => panic!("expected an error, got {:?}", value),
        Err(e) => {
            let text = format!("{}", e);
            assert!(text.contains("cannot assign to 'total'"), "{}", text);
        }
    }
}

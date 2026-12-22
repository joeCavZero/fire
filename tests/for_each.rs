//! `for each v in xs { }` and `for each i, v in xs { }` over vectors and maps.

mod common;

use fire::core::*;
use fire::lexer::*;
use fire::parser::*;

fn script(source: &str) -> Result<FireAST, FireError> {
    parse_script(lex_source(source.to_string(), 0)?)
}

fn ast_text(source: &str) -> String {
    match script(source) {
        Ok(ast) => format!("{:?}", ast),
        Err(e) => panic!("expected {:?} to parse, got {:?}", source, e),
    }
}

fn assert_parse_error(source: &str, needle: &str) {
    match script(source) {
        Ok(ast) => panic!(
            "expected {:?} to fail with {:?}, got {:?}",
            source, needle, ast
        ),
        Err(e) => {
            let text = format!("{}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

/// A unit with the host functions `push(v, x)` and `pop(v)`, so tests can
/// grow and shrink a vector while a loop walks it.
fn unit_with_vector_functions(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();

    unit.register_immutable_native_function(env, "push", |ctx| {
        let value = match ctx.get_arg_cell(1) {
            Some(cell) => cell.clone(),
            None => return Err(FireError::InvalidState("push(v, x)".to_string())),
        };

        match ctx.get_arg_value_mut(0) {
            Ok(FireValue::Box(FireBox::Vector(vector))) => {
                vector.push(value);
                Ok(FireBinded::Mutable(FireCell::Nil))
            }
            Ok(_) => Err(FireError::ExpectedVector),
            Err(e) => Err(e),
        }
    })
    .expect("push");

    unit.register_immutable_native_function(env, "pop", |ctx| match ctx.get_arg_value_mut(0) {
        Ok(FireValue::Box(FireBox::Vector(vector))) => {
            vector.values.pop();
            Ok(FireBinded::Mutable(FireCell::Nil))
        }
        Ok(_) => Err(FireError::ExpectedVector),
        Err(e) => Err(e),
    })
    .expect("pop");

    unit
}

fn run(body: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = unit_with_vector_functions(&mut env);
    let source = format!("return func() {{ {} }};", body);

    env.run_function_from_source_using(&source, &unit, vec![], 0)
        .map(|cell| cell.value().clone())
}

fn run_int(body: &str) -> isize {
    match run(body) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", body, other),
    }
}

fn run_bool(body: &str) -> bool {
    match run(body) {
        Ok(FireCell::Bool(value)) => value,
        other => panic!("expected a bool from {:?}, got {:?}", body, other),
    }
}

fn assert_runtime_error(body: &str, needle: &str) {
    match run(body) {
        Ok(value) => panic!(
            "expected {:?} to fail with {:?}, got {:?}",
            body, needle, value
        ),
        Err(e) => {
            let text = format!("{}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

// ---------------------------------------------------------------- parsing

#[test]
fn parses_one_or_two_names() {
    let one = ast_text("for each v in xs { }");
    assert!(one.contains("ForEach"), "{}", one);
    assert!(one.contains("position_name: None"), "{}", one);

    let two = ast_text("for each i, v in xs { }");
    assert!(two.contains("position_name: Some"), "{}", two);

    let hinted = ast_text("for each k: string, v: vec[int]|nil in m { }");
    assert_eq!(hinted.matches("type_hint: Some").count(), 2, "{}", hinted);

    // `for (` is still the classic for.
    let classic = ast_text("for (var i = 0; i < 3; i++) { }");
    assert!(classic.contains("For(FireForStatement"), "{}", classic);
}

#[test]
fn each_and_in_are_not_reserved() {
    ast_text("var each = 1; var in = 2; for each each in [each, in] { }");
}

#[test]
fn syntax_errors() {
    assert_parse_error(
        "for each a, b, c in xs { }",
        "'for each' takes one or two variables",
    );
    assert_parse_error(
        "for each v of xs { }",
        "expected 'in' after the loop variables",
    );
    assert_parse_error("for each in xs { }", "expected a loop variable name");
    assert_parse_error("for v in xs { }", "expected '(' or 'each' after 'for'");
    assert_parse_error("for each v in xs;", "");
}

// ---------------------------------------------------------------- vectors

#[test]
fn vector_values() {
    assert_eq!(
        run_int("var s = 0; for each v in [1, 2, 3] { s += v; } return s;"),
        6
    );
    assert_eq!(run_int("var n = 0; for each v in [] { n++; } return n;"), 0);
}

#[test]
fn vector_index_and_value() {
    assert_eq!(
        run_int("var s = 0; for each i, v in [10, 20, 30] { s += i * v; } return s;"),
        80
    );
}

#[test]
fn type_hint_is_accepted() {
    assert_eq!(
        run_int("var s = 0; for each i: int, v: int in [5, 6] { s += i + v; } return s;"),
        12
    );
}

#[test]
fn iterable_is_evaluated_once() {
    let body = r#"
        var calls = {"n" = 0};
        var make = func(c) { c["n"]++; return [1, 2, 3]; };
        var s = 0;
        for each v in make(calls) { s += v; }
        return calls["n"] * 100 + s;
    "#;
    assert_eq!(run_int(body), 106);
}

#[test]
fn push_during_iteration_extends_the_loop() {
    let body = "
        var v = [1];
        var seen = 0;
        for each x in v {
            if x < 5 { push(v, x + 1); }
            seen++;
        }
        return seen;
    ";
    assert_eq!(run_int(body), 5);
}

#[test]
fn shrinking_during_iteration_ends_the_loop_early() {
    let body = "
        var v = [1, 2, 3, 4];
        var seen = 0;
        for each x in v { pop(v); seen++; }
        return seen;
    ";
    assert_eq!(run_int(body), 2);
}

#[test]
fn elements_are_read_without_copy() {
    // Writing v[i] during the loop is seen by later steps.
    let body = "
        var v = [1, 2, 3];
        var s = 0;
        for each i, x in v {
            if i + 1 < 3 { v[i + 1] = 100; }
            s += x;
        }
        return s;
    ";
    assert_eq!(run_int(body), 201);
}

#[test]
fn reassigning_the_source_variable_does_not_change_the_loop() {
    let body = "
        var v = [1, 2, 3];
        var s = 0;
        for each x in v { v = [100]; s += x; }
        return s;
    ";
    assert_eq!(run_int(body), 6);
}

// ---------------------------------------------------------------- maps

#[test]
fn map_values_in_insertion_order() {
    assert!(run_bool(
        r#"var s = ""; for each v in {"b" = "1", "a" = "2", "c" = "3"} { s = s .. v; } return s == "123";"#
    ));
}

#[test]
fn map_keys_and_values() {
    assert!(run_bool(
        r#"var s = "";
           for each k, v in {"b" = 1, "a" = 2} { s = s .. k .. (v as string); }
           return s == "b1a2";"#
    ));
    assert_eq!(
        run_int(
            "var s = 0; for each k, v in {1 = 10, 2 = 20, true = 0} { if v != 0 { s += k * v; } } return s;"
        ),
        50
    );
}

#[test]
fn changing_values_during_map_iteration_is_allowed() {
    assert_eq!(
        run_int(
            r#"var m = {"a" = 1, "b" = 2};
               for each k, v in m { m[k] = v * 10; }
               return m["a"] + m["b"];"#
        ),
        30
    );
}

#[test]
fn inserting_or_removing_keys_during_map_iteration_is_an_error() {
    let message = "the map gained or lost keys during 'for each'";
    assert_runtime_error(
        r#"var m = {"a" = 1, "b" = 2}; for each k in m { m["c"] = 3; } return 0;"#,
        message,
    );
    assert_runtime_error(
        r#"var m = {"a" = 1, "b" = 2}; for each k, v in m { m.remove(k); } return 0;"#,
        message,
    );
    // Also caught when the change happens in the last step.
    assert_runtime_error(
        r#"var m = {"a" = 1}; for each k, v in m { m["z"] = 0; } return 0;"#,
        message,
    );
    // Removing and inserting back still counts as a change.
    assert_runtime_error(
        r#"var m = {"a" = 1}; for each k, v in m { m.remove("a"); m["a"] = 1; } return 0;"#,
        message,
    );
}

#[test]
fn map_can_change_after_the_loop() {
    assert_eq!(
        run_int(
            r#"var m = {"a" = 1, "b" = 2};
               var doomed = [];
               for each k, v in m { if v > 1 { doomed = [k]; } }
               for each k in doomed { m.remove(k); }
               return m.len();"#
        ),
        1
    );
}

// ---------------------------------------------------------------- loop variables

#[test]
fn loop_variables_are_const() {
    // Rejected when the function is compiled.
    assert_runtime_error(
        "for each v in [1] { v = 2; } return 0;",
        "cannot assign to 'v': it is declared const",
    );
    assert_runtime_error(
        "for each i, v in [1] { i = 2; } return 0;",
        "cannot assign to 'i': it is declared const",
    );
    assert_runtime_error(
        r#"for each k, v in {"a" = 1} { k = "b"; } return 0;"#,
        "cannot assign to 'k': it is declared const",
    );
}

#[test]
fn scalars_are_copies_and_containers_are_references() {
    // A scalar loop variable is a copy: changing the vector afterwards does
    // not change it.
    assert_eq!(
        run_int("var v = [1]; var s = 0; for each x in v { v[0] = 9; s = x; } return s;"),
        1
    );
    // A vector element that is a vector arrives as a reference to it.
    assert_eq!(
        run_int(
            "var inner = [1, 2]; var outer = [inner];
             var s = 0;
             for each xs in outer { inner[0] = 50; s = xs[0]; }
             return s;"
        ),
        50
    );
    // The variable is const, the item is not: the body can change it.
    assert_eq!(
        run_int("var outer = [[1]]; for each xs in outer { xs[0] = 2; } return outer[0][0];"),
        2
    );
    assert_eq!(
        run_int(
            "type P { var x; } var objs = [P:{x = 5}, P:{x = 6}];
             for each v in objs { v.x = 1; v.x++; } return objs[0].x * 10 + objs[1].x;"
        ),
        22
    );
    common::assert_frozen(
        "var outer = [freeze([1])]; for each xs in outer { xs[0] = 2; } return 0;",
        "vector",
    );
}

#[test]
fn loop_variables_shadow_and_do_not_leak() {
    assert_eq!(
        run_int("const v = 7; var s = 0; for each v in [1, 2] { s += v; } return s + v;"),
        10
    );
    assert!(run("for each v in [1] { } return v;").is_err());
}

// ---------------------------------------------------------------- control flow

#[test]
fn break_and_continue() {
    assert_eq!(
        run_int(
            "var s = 0;
             for each v in [1, 2, 3, 4, 5] {
                 if v == 2 { continue; }
                 if v == 4 { break; }
                 s += v;
             }
             return s;"
        ),
        4
    );
    assert_eq!(
        run_int(
            r#"var s = 0;
               for each k, v in {"a" = 1, "b" = 2, "c" = 3} {
                   if k == "a" { continue; }
                   s += v;
                   if k == "b" { break; }
               }
               return s;"#
        ),
        2
    );
}

#[test]
fn return_from_inside_the_loop() {
    let body = r#"
        var find = func(m, wanted) {
            for each k, v in m { if v == wanted { return k; } }
            return "none";
        };
        var m = {"x" = 1, "y" = 2};
        return find(m, 2) == "y" & find(m, 3) == "none";
    "#;
    assert!(run_bool(body));
}

#[test]
fn nested_loops() {
    assert_eq!(
        run_int(
            "var s = 0; for each a in [1, 2] { for each b in [10, 20] { s += a * b; } } return s;"
        ),
        90
    );
    assert_eq!(
        run_int(
            r#"var s = 0;
               var grid = {"r1" = [1, 2], "r2" = [3, 4]};
               for each name, row in grid {
                   for each i, x in row {
                       if i == 1 { continue; }
                       s += x;
                   }
               }
               return s;"#
        ),
        4
    );
    // The same names in nested loops shadow the outer ones.
    assert_eq!(
        run_int(
            "var s = 0;
             for each i, v in [1, 2] { for each i, v in [10] { s += i + v; } s += i; }
             return s;"
        ),
        21
    );
}

#[test]
fn consecutive_loops_reuse_slots() {
    assert_eq!(
        run_int(
            "var s = 0;
             for each v in [1, 2] { s += v; }
             for each v in [3, 4] { s += v; }
             for (var i = 0; i < 2; i++) { s += i; }
             return s;"
        ),
        11
    );
}

// ---------------------------------------------------------------- other types

#[test]
fn other_types_are_runtime_errors() {
    for (iterable, kind) in [
        (r#""abc""#, "string"),
        ("1", "int"),
        ("nil", "nil"),
        ("Point:{x = 1}", "object"),
    ] {
        assert_runtime_error(
            &format!(
                "type Point {{ var x: int; }} for each v in {} {{ }} return 0;",
                iterable
            ),
            &format!(
                "'for each' iterates vectors and maps; this value is a {}",
                kind
            ),
        );
    }
}

#[test]
fn works_in_program_mode() {
    let source = r#"
        var totals = {"a" = [1, 2], "b" = [3]};

        func main() {
            var s = 0;
            for each name, values in totals {
                for each v in values { s += v; }
            }
            return s;
        }
    "#;

    let mut env = FireEnv::new();
    let unit = env
        .load_program_from_source(source, 0)
        .expect("program should compile");
    env.run(unit.init().unwrap(), &unit).expect("program init");

    match env.run_global_function("main", &unit, vec![]) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(6)), "{:?}", cell),
        Err(e) => panic!("program failed: {:?}", e),
    }
}

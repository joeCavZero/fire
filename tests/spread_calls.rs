//! Spread arguments (`f(args...)`) in every kind of call. A method call
//! behaves the same with and without `try`, errors included.

mod common;

use fire::core::*;

/// `count(all...)` returns how many arguments it got, receiver included;
/// `join(self, a, b, c)` shows their order. The hook `total` on maps returns
/// `100 * arguments + the sum of the int arguments` (receiver excluded), and
/// `consts` and `frozens` count the arguments with a const mark (always none)
/// and the frozen ones. `change`, `deep` and `bump` write to their
/// arguments.
const SETUP: &str = r#"
    type P {
        var count = func(all...) { var n = 0; for each i, v in all { n++; } return n; };
        var join = func(self, a, b, c) { return a * 100 + b * 10 + c; };
        var change = func(self, a) { a[0] = 9; return 1; };
        var deep = func(self, a) { a[0][0] = 9; return 1; };
        var bump = func(self, a, b) { a += 10; return a + b; };
    }
    var count = func(all...) { var n = 0; for each i, v in all { n++; } return n; };
    var change = func(a) { a[0] = 9; return 1; };
    var deep = func(a) { a[0][0] = 9; return 1; };
    var bump = func(a, b) { a += 10; return a + b; };
    var p = P:{};
    var m = {"a" = 1, "b" = 2};
    var none = [];
"#;

fn run(body: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let mut unit = common::freeze_unit(&mut env);

    unit.register_custom_access(&mut env, "total", |ctx| {
        let args = ctx.args_len() as isize - 1;
        let mut sum = 0;

        for index in 1..ctx.args_len() {
            if let Some(FireCell::Int(value)) = ctx.get_arg_cell(index).map(|cell| cell.value()) {
                sum += value;
            }
        }

        Ok(FireBinded::Mutable(FireCell::Int(args * 100 + sum)))
    })
    .expect("hook registered");

    unit.register_custom_access(&mut env, "consts", |ctx| {
        let consts = (1..ctx.args_len())
            .filter(|index| matches!(ctx.get_arg_cell(*index), Some(FireBinded::Immutable(_))))
            .count();

        Ok(FireBinded::Mutable(FireCell::Int(consts as isize)))
    })
    .expect("hook registered");

    unit.register_custom_access(&mut env, "frozens", |ctx| {
        let frozens = (1..ctx.args_len())
            .filter_map(|index| ctx.get_arg_cell(index))
            .filter(|cell| ctx.env().is_frozen(cell.value()))
            .count();

        Ok(FireBinded::Mutable(FireCell::Int(frozens as isize)))
    })
    .expect("hook registered");

    let source = format!("return func() {{ {} {} }};", SETUP, body);

    env.run_function_from_source_using(&source, &unit, vec![], 0)
        .map(|cell| cell.value().clone())
}

/// `call` gives `expected` both as written and after `try`.
fn assert_int(call: &str, expected: isize) {
    for body in [
        format!("return {};", call),
        format!("return try {} else -1;", call),
    ] {
        match run(&body) {
            Ok(FireCell::Int(value)) => assert_eq!(value, expected, "{}", body),
            other => panic!("expected {} from {:?}, got {:?}", expected, body, other),
        }
    }
}

fn assert_bool(call: &str, expected: bool) {
    for body in [
        format!("return {};", call),
        format!("return try {} else nil;", call),
    ] {
        match run(&body) {
            Ok(FireCell::Bool(value)) => assert_eq!(value, expected, "{}", body),
            other => panic!("expected {} from {:?}, got {:?}", expected, body, other),
        }
    }
}

/// `call` cannot be made at all: `try` does not hide the error.
fn assert_error_even_in_try(call: &str, needle: &str) {
    for body in [
        format!("return {};", call),
        format!("return try {} else -1;", call),
    ] {
        match run(&body) {
            Ok(value) => panic!("expected {:?} to fail, got {:?}", body, value),
            Err(e) => {
                let text = format!("{}", e);
                assert!(
                    text.contains(needle),
                    "{}: expected {:?} in {}",
                    body,
                    needle,
                    text
                );
            }
        }
    }
}

#[test]
fn object_method() {
    assert_int("p.count([7, 8]...)", 3);
    assert_int("p.count(7, [8, 9]...)", 4);
    assert_int("p.count(none...)", 1);
    assert_int("p.count(7, none...)", 2);

    assert_int("p.join([1, 2, 3]...)", 123);
    assert_int("p.join(1, [2, 3]...)", 123);
    assert_int("p.join(1, 2, 3, none...)", 123);
}

#[test]
fn native_map_method() {
    assert_bool(r#"m.has(["a"]...)"#, true);
    assert_bool(r#"m.has(["z"]...)"#, false);
    assert_bool(r#"m.has("a", none...)"#, true);
    assert_bool(r#"m.remove(["a"]...)"#, true);
    assert_int("m.len(none...)", 2);

    // The method counts the spread values, not the vector.
    for (call, message) in [
        (r#"m.has(["a", "b"]...)"#, "'has' takes 1 argument, found 2"),
        (r#"m.has("a", ["b"]...)"#, "'has' takes 1 argument, found 2"),
        ("m.has(none...)", "'has' takes 1 argument, found 0"),
    ] {
        match run(&format!("return {};", call)) {
            Ok(value) => panic!("expected {:?} to fail, got {:?}", call, value),
            Err(e) => assert!(format!("{}", e).contains(message), "{}: {}", call, e),
        }

        // An error of the method itself is what `try` handles.
        assert!(
            matches!(
                run(&format!("return try {} else -1;", call)),
                Ok(FireCell::Int(-1))
            ),
            "{}",
            call
        );
    }
}

#[test]
fn access_hook() {
    assert_int("m.total([1, 2]...)", 203);
    assert_int("m.total(1, [2, 3]...)", 306);
    assert_int("m.total(none...)", 0);
    assert_int("m.total(1, none...)", 101);
    assert_int("p.total(1, [2, 3]...)", 306);
}

#[test]
fn method_calls_nested_in_arguments() {
    assert_int("p.join(p.count(none...), [p.count([0]...), 3]...)", 123);
    assert_int("p.count(m.keys(none...)...)", 3);
}

#[test]
fn spreading_something_that_is_not_a_vector() {
    // A function, an object method, a native map method and an access hook.
    for callee in ["count", "p.count", "m.has", "m.total"] {
        for (value, kind) in [
            ("5", "int"),
            ("1.5", "f32"),
            ("true", "bool"),
            ("nil", "nil"),
            ("\"ab\"", "string"),
            ("m", "map"),
            ("p", "object"),
        ] {
            let message = format!("cannot spread {}: expected a vector", kind);

            assert_error_even_in_try(&format!("{}({}...)", callee, value), &message);
            assert_error_even_in_try(&format!("{}(1, {}...)", callee, value), &message);
        }
    }
}

/// The four ways to call with a spread: `change` writes 9 to the first item
/// of its argument.
const CHANGE_CALLS: [(&str, &str); 4] = [
    ("change(", ""),
    ("p.change(", ""),
    ("try change(", " else -1"),
    ("try p.change(", " else -1"),
];

/// Runs `declarations`, then spreads `spread` into `change` in the four ways,
/// and returns what each call and then `read` gave.
fn change_results(
    declarations: &str,
    spread: &str,
    read: &str,
) -> Vec<(String, Result<FireCell, FireError>)> {
    CHANGE_CALLS
        .iter()
        .map(|(start, end)| {
            let call = format!("{}{}...){}", start, spread, end);
            let body = format!(
                "{} var result = {}; return result * 100 + {};",
                declarations, call, read
            );
            let result = run(&body);
            (body, result)
        })
        .collect()
}

fn assert_changes(declarations: &str, spread: &str, read: &str) {
    for (body, result) in change_results(declarations, spread, read) {
        assert!(
            matches!(result, Ok(FireCell::Int(109))),
            "expected {:?} to change the item, got {:?}",
            body,
            result
        );
    }
}

/// Plain calls fail with the frozen error; with `try` the `else` value is used
/// and the item keeps its value, 1.
fn assert_refuses_change(declarations: &str, spread: &str, read: &str) {
    for (body, result) in change_results(declarations, spread, read) {
        if body.contains("= try ") {
            assert!(
                matches!(result, Ok(FireCell::Int(-99))),
                "expected {:?} to keep the item, got {:?}",
                body,
                result
            );
        } else {
            match result {
                Ok(value) => panic!("expected {:?} to fail, got {:?}", body, value),
                Err(e) => {
                    let text = format!("{}", e);
                    assert!(
                        text.contains(&common::frozen("vector")),
                        "{}: {}",
                        body,
                        text
                    );
                }
            }
        }
    }
}

#[test]
fn items_of_a_mutable_vector_stay_mutable() {
    assert_changes("var v = [[1]];", "v", "v[0][0]");
    assert_changes(r#"var o = {"v" = [[1]]};"#, r#"o["v"]"#, r#"o["v"][0][0]"#);
}

#[test]
fn items_of_a_const_vector_are_mutable() {
    assert_changes("const c = [[1]];", "c", "c[0][0]");
    assert_changes("const c = [[1]]; var v = c;", "v", "c[0][0]");
}

#[test]
fn items_of_a_frozen_vector_are_frozen() {
    assert_refuses_change("const c = freeze([[1]]);", "c", "c[0][0]");
    assert_refuses_change("var c = freeze([[1]]); var v = c;", "v", "c[0][0]");
    // Only the item is frozen, not the vector.
    assert_refuses_change("var c = [freeze([1])];", "c", "c[0][0]");
}

#[test]
fn items_of_a_vector_reached_through_another_value() {
    for (value, spread) in [
        ("[[[1]]]", "c[0]"),
        (r#"{"v" = [[1]]}"#, r#"c["v"]"#),
        ("Q:{v = [[1]]}", "c.v"),
    ] {
        let read = format!("{}[0][0]", spread);

        assert_changes(
            &format!("type Q {{ var v; }} const c = {};", value),
            spread,
            &read,
        );
        assert_refuses_change(
            &format!("type Q {{ var v; }} const c = freeze({});", value),
            spread,
            &read,
        );
    }
}

#[test]
fn items_nested_deeper() {
    for call in ["deep(c...)", "p.deep(c...)"] {
        for (declaration, plain) in [
            ("const c = [[[1]]];", Ok(9)),
            ("const c = freeze([[[1]]]);", Err(common::frozen("vector"))),
        ] {
            let body = format!("{} {}; return c[0][0][0];", declaration, call);
            match (&plain, run(&body)) {
                (Ok(expected), Ok(FireCell::Int(value))) => assert_eq!(value, *expected),
                (Err(needle), Err(e)) => assert!(format!("{}", e).contains(needle), "{}", e),
                (_, other) => panic!("{:?}: {:?}", body, other),
            }

            let body = format!("{} try {} else 0; return c[0][0][0];", declaration, call);
            match run(&body) {
                Ok(FireCell::Int(value)) => assert_eq!(value, plain.unwrap_or(1), "{}", body),
                other => panic!("{:?}: {:?}", body, other),
            }
        }
    }
}

/// Parameters can always be reassigned, whatever the argument was.
#[test]
fn scalar_items_of_a_const_vector() {
    for (vector, items) in [
        ("const", "[1, 2]"),
        ("var", "[1, 2]"),
        ("var", "freeze([1, 2])"),
    ] {
        for call in ["bump(c...)", "p.bump(c...)"] {
            for body in [
                format!("{} c = {}; return {} * 10 + c[0];", vector, items, call),
                format!(
                    "{} c = {}; var r = try {} else -1; return r * 10 + c[0];",
                    vector, items, call
                ),
            ] {
                match run(&body) {
                    Ok(FireCell::Int(value)) => assert_eq!(value, 131, "{}", body),
                    other => panic!("expected 131 from {:?}, got {:?}", body, other),
                }
            }
        }
    }
}

/// An access hook receives the items themselves: never marked as const, frozen
/// when the item is (a scalar has no such state).
#[test]
fn hooks_receive_the_items_of_the_vector() {
    for (declaration, frozens) in [
        ("const c = [[1], 2];", 0),
        ("var c = [[1], 2];", 0),
        ("const c = freeze([[1], 2]);", 1),
        ("var c = [freeze([1]), [2]];", 1),
    ] {
        for (hook, expected) in [("consts", 0), ("frozens", frozens)] {
            for call in [
                format!("m.{}(c...)", hook),
                format!("try m.{}(c...) else -1", hook),
            ] {
                match run(&format!("{} return {};", declaration, call)) {
                    Ok(FireCell::Int(value)) => {
                        assert_eq!(value, expected, "{} {}", declaration, call)
                    }
                    other => panic!("expected {} from {:?}, got {:?}", expected, call, other),
                }
            }
        }
    }
}

#[test]
fn spread_must_be_the_last_argument() {
    for receiver in ["p.count", "m.has", "m.total"] {
        for args in ["none..., 1", "none..., none..."] {
            assert_error_even_in_try(
                &format!("{}({})", receiver, args),
                "variadic unpacking must be the last argument",
            );
        }
    }
}

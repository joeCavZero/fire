//! Spread arguments (`f(args...)`) in every kind of call. A method call
//! behaves the same with and without `try`, errors included.

use fire::core::*;

/// `count(all...)` returns how many arguments it got, receiver included;
/// `join(self, a, b, c)` shows their order. The hook `total` on maps returns
/// `100 * arguments + the sum of the int arguments` (receiver excluded), and
/// `consts` counts the const ones. `change`, `deep` and `bump` write to their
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
    let mut unit = FireUnit::library();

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

/// Plain calls fail with the const error; with `try` the `else` value is used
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
                    assert!(text.contains("CannotMutateImmutable"), "{}: {}", body, text);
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
fn items_of_a_const_vector_are_const() {
    assert_refuses_change("const c = [[1]];", "c", "c[0][0]");
    // A `var` copy of a const container is still deeply const.
    assert_refuses_change("const c = [[1]]; var v = c;", "v", "c[0][0]");
}

#[test]
fn items_of_a_vector_reached_through_a_const_are_const() {
    assert_refuses_change("const c = [[[1]]];", "c[0]", "c[0][0][0]");
    assert_refuses_change(
        r#"const c = {"v" = [[1]]};"#,
        r#"c["v"]"#,
        r#"c["v"][0][0]"#,
    );
    assert_refuses_change(
        "type Q { var v; } const c = Q:{v = [[1]]};",
        "c.v",
        "c.v[0][0]",
    );
}

#[test]
fn items_nested_deeper_in_a_const_vector_are_const() {
    for call in ["deep(c...)", "p.deep(c...)"] {
        let declarations = "const c = [[[1]]];";

        match run(&format!("{} {}; return 0;", declarations, call)) {
            Ok(value) => panic!("expected {:?} to fail, got {:?}", call, value),
            Err(e) => assert!(format!("{}", e).contains("CannotMutateImmutable"), "{}", e),
        }

        let body = format!("{} try {} else 0; return c[0][0][0];", declarations, call);
        assert!(matches!(run(&body), Ok(FireCell::Int(1))), "{}", body);
    }
}

/// Parameters can always be reassigned, whatever the argument was.
#[test]
fn scalar_items_of_a_const_vector() {
    for vector in ["const", "var"] {
        for call in ["bump(c...)", "p.bump(c...)"] {
            for body in [
                format!("{} c = [1, 2]; return {} * 10 + c[0];", vector, call),
                format!(
                    "{} c = [1, 2]; var r = try {} else -1; return r * 10 + c[0];",
                    vector, call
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

/// An access hook on a map sees the binding of each item.
#[test]
fn hooks_receive_the_items_of_a_const_vector_as_const() {
    for (declaration, expected) in [("const c = [[1], 2];", 2), ("var c = [[1], 2];", 0)] {
        for call in ["m.consts(c...)", "try m.consts(c...) else -1"] {
            match run(&format!("{} return {};", declaration, call)) {
                Ok(FireCell::Int(value)) => assert_eq!(value, expected, "{} {}", declaration, call),
                other => panic!("expected {} from {:?}, got {:?}", expected, call, other),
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

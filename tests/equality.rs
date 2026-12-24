//! `==` and `!=`: numbers, strings, bools, types and nil are compared by
//! value; anything else by identity, unless the host's hook has a comparison
//! for the operands.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{check_error, check_int};
use fire::core::*;

/// Declarations giving two different values, `a` and `b`, of each kind.
/// `current_thread()` and `other_thread()` come from the host.
const KINDS: [(&str, &str); 7] = [
    ("vector", "var a = [1]; var b = [1];"),
    ("map", "var a = {1 = 1}; var b = {1 = 1};"),
    (
        "object",
        "type P { var x; } var a = P:{x = 1}; var b = P:{x = 1};",
    ),
    (
        "function",
        "var a = func() { return 1; }; var b = func() { return 1; };",
    ),
    (
        "operation",
        "var a = oper(x, y) { return x; }; var b = oper(x, y) { return x; };",
    ),
    (
        "module",
        "var a = mod { var x = 1; }; var b = mod { var x = 1; };",
    ),
    (
        "thread",
        "var a = current_thread(); var b = other_thread();",
    ),
];

fn unit(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();
    unit.register_immutable_native_function(env, "current_thread", |ctx| {
        Ok(FireBinded::Mutable(FireCell::Reference(ctx.thread())))
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "other_thread", |ctx| {
        let thread = ctx.thread();
        let value = ctx.get_value(thread).expect("the thread").clone();
        Ok(FireBinded::Mutable(FireCell::Reference(
            ctx.create_value(value),
        )))
    })
    .expect("registered");
    unit
}

fn run_with(env: &mut FireEnv, unit: &FireUnit, body: &str) -> Result<FireCell, FireError> {
    let source = format!("return func() {{ {} }};", body);
    env.run_function_from_source_using(&source, unit, vec![], 0)
        .map(|cell| cell.value().clone())
}

fn run(body: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = unit(&mut env);
    run_with(&mut env, &unit, body)
}

fn check_bool(source: &str, result: Result<FireCell, FireError>, expected: bool) {
    match result {
        Ok(FireCell::Bool(value)) => assert_eq!(value, expected, "{}", source),
        other => panic!("expected {} from {:?}, got {:?}", expected, source, other),
    }
}

/// `left == right` is `equal` and `left != right` the opposite.
fn assert_equality(declarations: &str, left: &str, right: &str, equal: bool) {
    for (operator, expected) in [("==", equal), ("!=", !equal)] {
        let body = format!("{} return {} {} {};", declarations, left, operator, right);
        check_bool(&body, run(&body), expected);
    }
}

fn assert_program(globals: &str, left: &str, right: &str, equal: bool) {
    for (operator, expected) in [("==", equal), ("!=", !equal)] {
        let source = format!(
            "{} func main() {{ var l = a; return {} {} {}; }}",
            globals, left, operator, right
        );
        check_bool(&source, common::run_program(&source), expected);
    }
}

fn different_kinds(left: &str, right: &str, operator: &str) -> String {
    format!("cannot compare {} and {} with '{}'", left, right, operator)
}

// ---------------------------------------------------------------- identity

#[test]
fn every_kind_is_compared_by_identity() {
    for (_, declarations) in KINDS {
        assert_equality(declarations, "a", "a", true);
        assert_equality(declarations, "a", "b", false);
        assert_equality(&format!("{} var c = a;", declarations), "a", "c", true);
    }
    assert_equality("", "[1]", "[1]", false);
    assert_equality("", "{}", "{}", false);
}

#[test]
fn a_value_is_the_same_wherever_it_is_stored() {
    for (_, declarations) in KINDS {
        let places = format!(
            r#"{} type Box {{ var value; }}
               var v = [a, b]; var m = {{"a" = a}}; var o = Box:{{value = a}};
               mod n {{ var value; }} n:value = a;
               var same = func(p, all...) {{ return p == all[0]; }};
               var differ = func(p, all...) {{ return p != all[0]; }};
               var id = func(p) {{ return p; }};"#,
            declarations
        );

        for place in ["v[0]", r#"m["a"]"#, "o.value", "n:value", "id(a)"] {
            assert_equality(&places, "a", place, true);
            assert_equality(&places, place, "v[0]", true);
            assert_equality(&places, place, "b", false);
            assert_equality(&places, place, "v[1]", false);
        }

        assert_equality(&places, "same(a, a)", "true", true);
        assert_equality(&places, "same(a, b)", "true", false);
        assert_equality(&places, "differ(a, a)", "true", false);
        assert_equality(&places, "differ(a, b)", "true", true);
    }
}

#[test]
fn globals_and_locals() {
    for globals in [
        "var a = [1]; var b = [1]; var c = a;",
        "const a = {1 = 1}; const b = {1 = 1}; const c = a;",
        "type P { var x; } var a = P:{}; var b = P:{}; var c = a;",
        "func a() { return 1; } func b() { return 1; } var c = a;",
        "mod a { var x = 1; } mod b { var x = 1; } var c = a;",
        "oper a(x, y) { return x; } oper b(x, y) { return x; } var c = a;",
    ] {
        for (left, right, equal) in [
            ("a", "a", true),
            ("a", "l", true),
            ("l", "a", true),
            ("a", "c", true),
            ("l", "c", true),
            ("a", "b", false),
            ("l", "b", false),
        ] {
            assert_program(globals, left, right, equal);
        }
    }
}

/// A global the host registered, and a reference to its storage, which only a
/// host can hand over.
#[test]
fn storage_cells_are_resolved() {
    let mut env = FireEnv::new();
    let mut unit = unit(&mut env);
    let vector = env.create_heap_value(FireValue::Box(FireBox::Vector(FireVector::new_empty())));
    let storage = env.create_heap_value(FireValue::Cell(FireCell::Reference(vector)));
    unit.register_mutable_global(
        &mut env,
        "list",
        FireValue::Box(FireBox::Vector(FireVector::new_empty())),
    )
    .expect("registered");

    let body = "return func(a, b) {
        var l = list;
        return (a == b) & (l == list) & ([a][0] == b) & !(a != b) & (a != list);
    };";
    let args = [vector, storage].map(|ptr| FireBinded::Mutable(FireCell::Reference(ptr)));
    let result = env
        .run_function_from_source_using(body, &unit, args.to_vec(), 0)
        .map(|cell| cell.value().clone());
    check_bool(body, result, true);
}

#[test]
fn the_content_is_never_looked_at() {
    // Cycles would never end.
    let cycle = "var a = [0]; a[0] = a; var b = [0]; b[0] = b;";
    assert_equality(cycle, "a", "a", true);
    assert_equality(cycle, "a", "a[0]", true);
    assert_equality(cycle, "a", "b", false);
    // Neither changing nor freezing a value makes it another one.
    assert_equality("var a = [1]; var b = a; b[0] = 2;", "a", "b", true);
    common::assert_int(
        "var a = [1]; var b = freeze(a); if a == b { return 1; } return 0;",
        1,
    );
}

#[test]
fn objects_of_different_types_are_both_objects() {
    let objects = "type P { var x; } type Q { var x; } var a = P:{x = 1}; var b = Q:{x = 1};";
    assert_equality(objects, "a", "b", false);
}

/// Each evaluation of a literal gives a new value, functions included.
#[test]
fn each_evaluation_of_a_literal_is_a_new_value() {
    let make = "var make = func() { return func() { return 1; }; };
                var list = func() { return [1]; };";
    assert_equality(make, "make()", "make()", false);
    assert_equality(make, "list()", "list()", false);
}

#[test]
fn match_uses_identity_too() {
    let body = "var a = [1]; var b = [1];
        match a { b { return 1; } a { return 2; } else { return 3; } }";
    check_int(body, run(body), 2);
}

// ---------------------------------------------------------------- the core's own rules

#[test]
fn different_types_are_an_error() {
    let scalars = [
        ("int", "1"),
        ("bool", "true"),
        ("string", r#""a""#),
        ("type", "int"),
    ];

    for operator in ["==", "!="] {
        for (index, (kind, declarations)) in KINDS.iter().enumerate() {
            for (scalar, value) in scalars {
                for (left, right, kinds) in
                    [("a", value, (*kind, scalar)), (value, "a", (scalar, *kind))]
                {
                    let body = format!("{} return {} {} {};", declarations, left, operator, right);
                    check_error(
                        &body,
                        run(&body),
                        &different_kinds(kinds.0, kinds.1, operator),
                    );
                }
            }

            let (other, other_declarations) = KINDS[(index + 1) % KINDS.len()];
            let body = format!(
                "{} var first = a; if true {{ {} return first {} a; }}",
                declarations, other_declarations, operator
            );
            check_error(&body, run(&body), &different_kinds(kind, other, operator));
        }
    }

    let message = "equality needs two values of the same type (only nil compares with anything); convert one side with 'as'";
    check_error("message", run(r#"return [1] == "a";"#), message);
}

#[test]
fn nil_compares_with_anything() {
    for (_, declarations) in KINDS {
        assert_equality(declarations, "a", "nil", false);
        assert_equality(declarations, "nil", "a", false);
    }
}

#[test]
fn values_the_core_compares_by_itself() {
    assert_equality(r#"var a = "x"; var b = "x";"#, "a", "b", true);
    assert_equality("var a = 1; var b = 1;", "a", "b", true);
    assert_equality("var a = int; var b = int;", "a", "b", true);
    assert_equality("type P { var x; } type Q { var y; }", "P", "P", true);
    assert_equality("type P { var x; } type Q { var y; }", "P", "Q", false);
}

// ---------------------------------------------------------------- the host's hooks

type Calls = Rc<RefCell<Vec<&'static str>>>;

/// Hooks for `==` and/or `!=` that only know vectors: for two vectors they give
/// a function that ignores its operands and returns -7, so its result
/// cannot be taken for a built-in one; otherwise nil.
fn run_hooked(equals: bool, not_equals: bool, body: &str) -> (Result<FireCell, FireError>, usize) {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let mut env = FireEnv::new();
    let mut unit = unit(&mut env);
    let custom = env
        .run_function_from_source(
            "return func() { return func(a, b) { return -7; }; };",
            vec![],
            0,
        )
        .map(|cell| cell.value().clone())
        .expect("a function");
    let custom = match custom {
        FireCell::Reference(ptr) => {
            env.pinned_mut().insert(ptr);
            custom
        }
        other => panic!("expected a function, got {:?}", other),
    };

    let hook = |name: &'static str| {
        let calls = calls.clone();
        let custom = custom.clone();
        move |ctx: &mut FireNativeFunctionCallContext| {
            calls.borrow_mut().push(name);
            let vectors = [0, 1].iter().all(|index| {
                matches!(
                    ctx.get_arg_value(*index)
                        .as_ref()
                        .map(|value| value.value()),
                    Some(FireValue::Box(FireBox::Vector(_)))
                )
            });
            Ok(FireBinded::Mutable(if vectors {
                custom.clone()
            } else {
                FireCell::Nil
            }))
        }
    };

    if equals {
        unit.register_custom_equals(hook("==")).expect("registered");
    }
    if not_equals {
        unit.register_custom_not_equals(hook("!="))
            .expect("registered");
    }

    let result = run_with(&mut env, &unit, body);
    let count = calls.borrow().len();
    (result, count)
}

#[test]
fn a_hook_comes_before_identity() {
    for operator in ["==", "!="] {
        for right in ["a", "b"] {
            let body = format!("var a = [1]; var b = [1]; return a {} {};", operator, right);
            let (result, calls) = run_hooked(true, true, &body);
            check_int(&body, result, -7);
            assert_eq!(calls, 1);
        }
    }
}

#[test]
fn a_hook_that_gives_nil_leaves_the_default() {
    for (kind, declarations) in KINDS {
        if kind == "vector" {
            continue;
        }
        for (right, equal) in [("a", true), ("b", false)] {
            for (operator, expected) in [("==", equal), ("!=", !equal)] {
                let body = format!("{} return a {} {};", declarations, operator, right);
                let (result, calls) = run_hooked(true, true, &body);
                check_bool(&body, result, expected);
                assert_eq!(calls, 1, "{}", body);
            }
        }
    }

    // Different types: the hook is asked, then it is the usual error.
    for operator in ["==", "!="] {
        let body = format!(r#"return [1] {} "a";"#, operator);
        let (result, calls) = run_hooked(true, true, &body);
        check_error(
            &body,
            result,
            &different_kinds("vector", "string", operator),
        );
        assert_eq!(calls, 1);
    }

    // Nothing is left on the stack or lost from it.
    let body = "var m = {}; var x = 5; var r = [m == m, x, m != m]; return r[1] + x;";
    check_int(body, run_hooked(true, true, body).0, 10);
}

#[test]
fn each_operator_has_its_own_hook() {
    for (equals, not_equals, hooked, default) in
        [(true, false, "==", "!="), (false, true, "!=", "==")]
    {
        let body = format!("var a = [1]; return a {} a;", hooked);
        let (result, calls) = run_hooked(equals, not_equals, &body);
        check_int(&body, result, -7);
        assert_eq!(calls, 1);

        for (right, equal) in [("a", true), ("[1]", false)] {
            let body = format!("var a = [1]; return a {} {};", default, right);
            let (result, calls) = run_hooked(equals, not_equals, &body);
            check_bool(&body, result, equal == (default == "=="));
            assert_eq!(calls, 0);
        }
    }
}

#[test]
fn hooks_are_not_asked_about_what_the_core_compares() {
    for operands in [
        ("1", "1"),
        (r#""a""#, r#""a""#),
        ("true", "true"),
        ("int", "int"),
    ] {
        for operator in ["==", "!="] {
            let body = format!(
                "var a = {}; var b = {}; return a {} b;",
                operands.0, operands.1, operator
            );
            let (result, calls) = run_hooked(true, true, &body);
            check_bool(&body, result, operator == "==");
            assert_eq!(calls, 0, "{}", body);
        }
    }

    let (result, calls) = run_hooked(true, true, "return [1] == nil;");
    check_bool("nil", result, false);
    assert_eq!(calls, 0);

    let (result, calls) = run_hooked(true, true, r#"var a = 1; return a == "1";"#);
    check_error("kinds", result, &different_kinds("int", "string", "=="));
    assert_eq!(calls, 0);
}

/// Only equality has a default: another operator hook must give a function.
#[test]
fn nil_from_another_operator_hook_is_still_an_error() {
    let mut env = FireEnv::new();
    let mut unit = unit(&mut env);
    unit.register_custom_add(|_ctx| Ok(FireBinded::Mutable(FireCell::Nil)))
        .expect("registered");

    let result = run_with(&mut env, &unit, "return [1] + [1];");
    check_error("+", result, "custom binary operation expected callable");
}

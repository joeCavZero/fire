//! Frozen vectors, maps and objects (`FireEnv::freeze`): the state belongs to
//! the value, so no reference can change it. The tests reach it through two
//! host functions, `freeze` and `is_frozen` (see `common`).

mod common;

use common::*;
use fire::core::*;

const P: &str = "type P { var x; var y; const k = 1; }";

fn assert_true(body: &str) {
    match run(body) {
        Ok(FireCell::Bool(true)) => {}
        other => panic!("expected true from {:?}, got {:?}", body, other),
    }
}

// ---------------------------------------------------------------- every change

#[test]
fn a_frozen_vector_refuses_every_change() {
    for write in [
        "v[0] = 2;",
        "v[0] += 1;",
        "v[0] -= 1;",
        "v[0] *= 2;",
        "v[0]++;",
        "v[0]--;",
        "v[0], v[1] = 1, 2;",
        "v[0] = v[0];",
    ] {
        assert_frozen(
            &format!("var v = freeze([1, 2]); {} return 0;", write),
            "vector",
        );
    }
    assert_int("var v = freeze([1, 2]); return v[0] * 10 + v[1];", 12);
}

#[test]
fn a_frozen_map_refuses_every_change() {
    for write in [
        r#"m["a"] = 2;"#,
        r#"m["new"] = 2;"#,
        r#"m["a"] += 1;"#,
        r#"m["a"]++;"#,
        r#"m["a"]--;"#,
        r#"m.remove("a");"#,
        r#"m.remove("missing");"#,
        r#"var r = m.remove; r(m, "a");"#,
        r#"m.remove(["a"]...);"#,
    ] {
        assert_frozen(
            &format!(r#"var m = freeze({{"a" = 1}}); {} return 0;"#, write),
            "map",
        );
    }
    assert_int(
        r#"var m = freeze({"a" = 1}); try m.remove("a") else 0; return m["a"] * 10 + m.len();"#,
        11,
    );
    // The vector `keys` returns is new.
    assert_int(
        r#"var m = freeze({"a" = 1}); var k = m.keys(); k[0] = 5; return k[0];"#,
        5,
    );
}

#[test]
fn a_frozen_object_refuses_every_change() {
    for write in ["o.x = 2;", "o.x += 1;", "o.x++;", "o.x--;", "o.y = 2;"] {
        assert_frozen(
            &format!("{} var o = freeze(P:{{x = 1}}); {} return 0;", P, write),
            "object",
        );
    }
    assert_frozen(
        "type C { var n = 0; func add(self) { self.n++; } } var o = freeze(C:{}); o.add(); return 0;",
        "object",
    );
}

#[test]
fn freezing_an_object_does_not_freeze_its_type() {
    assert_int(
        &format!(
            "{} var a = freeze(P:{{x = 1}}); var b = P:{{x = 1}}; b.x = 2; P.x = 7; var c = P:{{}};
             return a.x * 100 + b.x * 10 + c.x;",
            P
        ),
        127,
    );
}

// ---------------------------------------------------------------- depth and sharing

#[test]
fn freezing_is_deep_through_vectors_maps_and_objects() {
    let value = r#"var inner = [1]; var o = P:{x = inner}; var m = {"o" = o};
                   var v = freeze([m]);"#;

    for (write, kind) in [
        ("inner[0] = 2;", "vector"),
        ("o.x = 2;", "object"),
        (r#"m["o"] = 2;"#, "map"),
        ("v[0] = 2;", "vector"),
        (r#"v[0]["o"].x[0] = 2;"#, "vector"),
    ] {
        assert_frozen(&format!("{} {} {} return 0;", P, value, write), kind);
    }
}

#[test]
fn freezing_does_not_enter_types_modules_functions_or_threads() {
    assert_int(
        "type T { var x = [1]; } mod n { var x = [1]; }
         var f = func() { return 3; };
         var v = freeze([T, n, f]);
         v[0].x[0] = 5; v[1]:x[0] = 6; T.x[0]++; n:x = [7];
         return T.x[0] * 100 + n:x[0] * 10 + v[2]();",
        673,
    );
    // On their own they are never frozen.
    assert_int(
        "mod n { var x = 1; } freeze(n); n:x = 2;
         type T { var x = 1; } freeze(T); T.x = 3; return n:x * 10 + T.x;",
        23,
    );
    assert_true("mod n { } type T { } return !is_frozen(freeze(n)) & !is_frozen(freeze(T));");
}

#[test]
fn every_reference_sees_the_same_state() {
    // Frozen after it was shared.
    for write in ["a[0] = 9;", "b[0] = 9;", "w[0][0] = 9;", "o.x[0] = 9;"] {
        assert_frozen(
            &format!(
                "{} var a = [1]; var b = a; var w = [a]; var o = P:{{x = a}}; freeze(b); {} return 0;",
                P, write
            ),
            "vector",
        );
    }
    // The containers that only refer to it are not frozen.
    assert_int(
        "var a = [1]; var w = [a]; freeze(a); w[0] = 5; return w[0];",
        5,
    );
}

#[test]
fn cycles_and_repeated_freezing() {
    assert_frozen(
        "var v = [0, 1]; v[0] = v; freeze(v); v[1] = 2; return 0;",
        "vector",
    );
    let cycle = format!(
        r#"{} var o = P:{{}}; var m = {{"o" = o}}; var v = [m]; o.x = v; freeze(o);"#,
        P
    );
    assert_frozen(&format!("{} o.x = 1; return 0;", cycle), "object");
    assert_frozen(&format!(r#"{} m["o"] = 1; return 0;"#, cycle), "map");
    assert_frozen(&format!("{} v[0] = 1; return 0;", cycle), "vector");
    assert_true(&format!(
        "{} freeze(o); freeze(v); return is_frozen(o) & is_frozen(m) & is_frozen(v);",
        cycle
    ));

    // A value whose items were frozen before.
    assert_frozen(
        "var a = [1]; freeze(a); var w = [a, [2]]; freeze(w); w[1][0] = 3; return 0;",
        "vector",
    );
}

#[test]
fn is_frozen() {
    assert_true("return !is_frozen([1]) & is_frozen(freeze([1]));");
    assert_true("var v = freeze([[1]]); return is_frozen(v[0]);");
    assert_true("var v = [freeze([1])]; return !is_frozen(v) & is_frozen(v[0]);");
    assert_true(r#"return !is_frozen({}) & is_frozen(freeze({}));"#);
    // Scalars have no such state; a string never changes, frozen or not.
    assert_true("return !is_frozen(freeze(1)) & !is_frozen(nil);");
    assert_true(r#"return is_frozen("a") & is_frozen(freeze("a")) & is_frozen("a" .. "b");"#);
    assert_true(r#"var v = ["a"]; return is_frozen(v[0]) & !is_frozen(v);"#);
    // Const is something else.
    assert_true("const v = [1]; return !is_frozen(v);");
}

// ---------------------------------------------------------------- const and frozen

#[test]
fn const_and_frozen_are_independent() {
    // Neither, const only, frozen only, both.
    assert_int("var v = [1]; v[0] = 2; v = [v[0] + 1]; return v[0];", 3);
    assert_int("const v = [1]; v[0] = 2; return v[0];", 2);
    assert_const_name("const v = [1]; v = [2]; return 0;");
    assert_frozen("var v = freeze([1]); v[0] = 2; return 0;", "vector");
    assert_int("var v = freeze([1]); v = [2]; v[0]++; return v[0];", 3);
    assert_frozen("const v = freeze([1]); v[0] = 2; return 0;", "vector");
    assert_const_name("const v = freeze([1]); v = [2]; return 0;");
}

#[test]
fn const_and_frozen_fields_and_members() {
    let o = format!("{} var o = P:{{x = 1}};", P);
    assert_const_field(&format!("{} o.k = 2; return 0;", o));
    assert_frozen(&format!("{} freeze(o); o.k = 2; return 0;", o), "object");

    // A var member holding a frozen value can be reassigned; a const one not.
    let n = "mod n { var a = freeze([1]); const b = freeze([1]); const c = [1]; }";
    assert_frozen(&format!("{} n:a[0] = 2; return 0;", n), "vector");
    assert_int(&format!("{} n:a = [5]; n:a[0]++; return n:a[0];", n), 6);
    assert_frozen(&format!("{} n:b[0] = 2; return 0;", n), "vector");
    assert_const_field(&format!("{} n:b = 2; return 0;", n));
    assert_int(&format!("{} n:c[0] = 2; return n:c[0];", n), 2);
    assert_const_field(&format!("{} n:c = 2; return 0;", n));
}

// ---------------------------------------------------------------- the ways a value travels

#[test]
fn for_each_parameters_variadics_and_spread() {
    let write = "var g = func(p) { p[0] = 9; }; var h = func(all...) { all[0][0] = 9; };";

    for call in ["g(v[0]);", "g(v...);", "h(v[0]);", "h(v...);"] {
        assert_frozen(
            &format!("{} var v = freeze([[1]]); {} return 0;", write, call),
            "vector",
        );
        assert_int(
            &format!("{} const v = [[1]]; {} return v[0][0];", write, call),
            9,
        );
    }

    assert_frozen(
        "for each x in freeze([[1]]) { x[0] = 9; } return 0;",
        "vector",
    );
    assert_frozen(
        r#"for each k, x in freeze({"a" = {}}) { x["b"] = 9; } return 0;"#,
        "map",
    );
    assert_int(
        "var s = 0; for each x in freeze([1, 2, 3]) { s += x; } return s;",
        6,
    );
    // A parameter can be reassigned whatever its argument is.
    assert_int(
        "var g = func(p) { p = [5]; p[0]++; return p[0]; }; return g(freeze([1]));",
        6,
    );
}

#[test]
fn conversions() {
    // The very same value.
    assert_frozen("var v = freeze([1]) as vec; v[0] = 2; return 0;", "vector");
    assert_frozen(r#"var m = freeze({}) as map; m["a"] = 2; return 0;"#, "map");

    // `o as P` is a new object: not frozen, with the same (frozen) items.
    let o = format!("{} var o = freeze(P:{{x = [1]}}); var q = o as P;", P)
        .replace("o as P;", "[o as P][0];");
    assert_int(&format!("{} q.y = 5; return q.y;", o), 5);
    assert_int(&format!("{} q.x = 5; return q.x * 10 + o.x[0];", o), 51);
    assert_frozen(&format!("{} q.x[0] = 5; return 0;", o), "vector");
    assert_frozen(&format!("{} o.y = 5; return 0;", o), "object");
    assert_const_field(&format!("{} q.k = 5; return 0;", o));
}

#[test]
fn an_object_built_with_frozen_values_is_not_frozen() {
    let o = "type D { var x = freeze([1]); } var o = D:{};";
    assert_frozen(&format!("{} o.x[0] = 2; return 0;", o), "vector");
    assert_int(&format!("{} o.x = 2; return o.x;", o), 2);
}

#[test]
fn try_handles_the_error_and_nothing_changes() {
    assert_int(
        "var v = freeze([1]); var g = func(p) { p[0] = 9; return 1; };
         var r = try g(v) else 5; return r * 10 + v[0];",
        51,
    );
}

#[test]
fn the_error_names_the_kind_and_position() {
    match run("var v = freeze([1]);\nv[0] = 2; return 0;") {
        Err(FireError::PositionedError { error, position }) => {
            assert!(
                matches!(&*error, FireError::FrozenValue(message)
                    if message == "cannot modify a frozen vector"),
                "{:?}",
                error
            );
            assert_eq!(position.line, 2);
        }
        other => panic!("expected a positioned error, got {:?}", other),
    }
}

// ---------------------------------------------------------------- globals

#[test]
fn globals_share_the_value_like_locals() {
    assert_program_int(
        "var c = [1]; var g = c; func main() { g[0] = 9; return c[0]; }",
        9,
    );
    assert_program_int(
        "const c = [[1]]; var g = c; func main() { g[0][0] = 9; g[0][0]++; return c[0][0]; }",
        10,
    );
    assert_program_int(
        "const c = [1]; var g; func main() { g = c; g[0] = 9; return c[0]; }",
        9,
    );
    assert_program_int(
        r#"const m = {}; var g = m; func main() { g["a"] = 9; return m["a"]; }"#,
        9,
    );
    assert_program_int(
        "type P { var x = 1; } const o = P:{}; var g = o; func main() { g.x = 9; return o.x; }",
        9,
    );
    assert_program_int(
        "mod n { var x = 1; } var g = n; func main() { g:x = 9; return n:x; }",
        9,
    );
    // Reassigning one name does not touch the other, nor a local that holds
    // the old value.
    assert_program_int(
        "var c = [1]; var g = c; func main() { var l = g; g = [5]; return c[0] * 100 + l[0] * 10 + g[0]; }",
        115,
    );
    assert_program_int(
        "var a = 1; var b = a; func main() { b++; return a * 10 + b; }",
        12,
    );
    // The same for a global function that is replaced by a wrapper.
    assert_program_int(
        "func one() { return 1; } var old = one;
         func main() { one = func() { return old() + 1; }; return one(); }",
        2,
    );
}

#[test]
fn frozen_globals() {
    let globals = "const c = freeze([[1]]); var g = c;";

    for write in ["g[0] = 2;", "g[0][0] = 2;", "c[0][0]++;"] {
        assert_program_error(
            &format!("{} func main() {{ {} return 0; }}", globals, write),
            &frozen("vector"),
        );
    }
    assert_program_int(
        &format!(
            "{} func main() {{ g = [5]; g[0]++; return g[0]; }}",
            globals
        ),
        6,
    );
    assert_program_error(
        &format!("{} func main() {{ c = 1; return 0; }}", globals),
        "it is declared const",
    );
}

// ---------------------------------------------------------------- the host API

/// Reassigning a global the host registered replaces the name's value, even
/// when the old value is frozen, and never changes the old value.
#[test]
fn globals_registered_by_the_host() {
    let run = |body: &str| {
        let mut env = FireEnv::new();
        let mut unit = freeze_unit(&mut env);
        let vector = FireVector::new(vec![FireBinded::Mutable(FireCell::Int(1))]);
        unit.register_mutable_global(&mut env, "list", FireValue::Box(FireBox::Vector(vector)))
            .expect("registered");
        let source = format!("func main() {{ {} }}", body);
        let program = env
            .load_program_from_source_using(&source, &unit, 0)
            .expect("compiles");
        env.run(program.init().unwrap(), &program)
            .expect("program init");
        env.run_global_function("main", &program, vec![])
            .map(|cell| cell.value().clone())
    };

    check_int("mutable", run("list[0] = 4; return list[0];"), 4);
    check_error(
        "frozen",
        run("freeze(list); list[0] = 4; return 0;"),
        &frozen("vector"),
    );
    check_int(
        "module member",
        run("var old = freeze(list); var again = [list, old]; return again[0][0] + again[1][0];"),
        2,
    );
}

#[test]
fn native_functions_cannot_change_a_frozen_value() {
    let mut env = FireEnv::new();
    let mut unit = freeze_unit(&mut env);

    // `set(v)`: 1 if it changed `v`, 2 if `v` is frozen, 3 for any other
    // reason; the argument and the pointer access agree.
    unit.register_immutable_native_function(&mut env, "set", |ctx| {
        let by_arg = match ctx.get_arg_value_mut(0) {
            Ok(FireValue::Box(FireBox::Vector(vector))) => {
                vector.push(FireBinded::Mutable(FireCell::Int(0)));
                1
            }
            Ok(_) => 3,
            Err(FireError::FrozenValue(_)) => 2,
            Err(_) => 3,
        };

        if let Some(FireCell::Reference(ptr)) = ctx.get_arg_cell(0).map(|c| c.value().clone()) {
            assert_eq!(
                matches!(ctx.get_value_mut(ptr), Err(FireError::FrozenValue(_))),
                by_arg == 2
            );
            assert_eq!(ctx.env_mut().modify_heap(ptr).is_err(), by_arg == 2);
        }

        Ok(FireBinded::Mutable(FireCell::Int(by_arg)))
    })
    .expect("registered");

    unit.register_immutable_native_operation(&mut env, "into", |ctx| {
        let left = match ctx.get_left_value_mut() {
            Ok(_) => 1,
            Err(e) if e.is_frozen_value() => 2,
            Err(_) => 3,
        };
        let right = match ctx.get_right_value_mut() {
            Ok(_) => 1,
            Err(e) if e.is_frozen_value() => 2,
            Err(_) => 3,
        };
        Ok(FireBinded::Mutable(FireCell::Int(left * 10 + right)))
    })
    .expect("registered");

    for (body, expected) in [
        ("return set([1]);", 1),
        ("const v = [1]; return set(v);", 1),
        ("return set(freeze([1]));", 2),
        ("return set(freeze([[1]])[0]);", 2),
        (r#"return set("a");"#, 2),
        ("return set(5);", 3),
        ("return set();", 3),
        ("return [1] into freeze([1]);", 12),
        ("return freeze([1]) into 5;", 23),
    ] {
        let source = format!("return func() {{ {} }};", body);
        let result = env
            .run_function_from_source_using(&source, &unit, vec![], 0)
            .map(|cell| cell.value().clone());
        check_int(body, result, expected);
    }
}

#[test]
fn the_environment_api() {
    let mut env = FireEnv::new();
    let inner = env.create_heap_value(FireValue::Box(FireBox::Vector(FireVector::new_empty())));
    let inner = FireCell::Reference(inner);
    let outer = env
        .create_vector_from_cells([FireBinded::Immutable(inner.clone())])
        .expect("vector");
    let cell = FireCell::Reference(outer);

    assert!(!env.is_frozen(&cell));
    env.freeze(&cell).expect("frozen");
    env.freeze(&cell).expect("frozen again");
    assert!(env.is_frozen(&cell) && env.is_frozen(&inner));

    let error = env.modify_heap(outer).map(|_| ()).expect_err("refused");
    assert!(matches!(error, FireError::FrozenValue(_)));
    let error = env
        .assign_heap(outer, FireValue::Cell(FireCell::Nil))
        .expect_err("refused");
    assert!(error.is_frozen_value());

    // The unchecked access, documented in docs/embedding.md.
    assert!(env.get_heap_mut(outer).is_some());

    // Through the storage of a global.
    let storage = env.create_heap_value(FireValue::Cell(cell));
    assert!(env.is_frozen(&FireCell::Reference(storage)));
    assert!(env.modify_heap(storage).is_err());

    assert!(!env.is_frozen(&FireCell::Int(1)));
    env.freeze(&FireCell::Int(1)).expect("nothing to do");
    assert!(
        env.freeze(&FireCell::Reference(FireHeapPtr(99_999)))
            .is_err()
    );
}

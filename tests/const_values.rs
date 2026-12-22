//! A value that came from a `const` stays read only when it is stored in a
//! mutable container and read back; the place that holds it can still be
//! reassigned, unless it was declared const.

use fire::core::*;

fn run(body: &str) -> Result<FireCell, FireError> {
    let source = format!("return func() {{ const c = [[1], 7, [[2]]]; {} }};", body);

    FireEnv::new()
        .run_function_from_source(&source, vec![], 0)
        .map(|cell| cell.value().clone())
}

fn run_program(source: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = env.load_program_from_source(source, 0)?;
    env.run(unit.init().expect("program init"), &unit)?;

    env.run_global_function("main", &unit, vec![])
        .map(|cell| cell.value().clone())
}

fn check_int(source: &str, result: Result<FireCell, FireError>, expected: isize) {
    match result {
        Ok(FireCell::Int(value)) => assert_eq!(value, expected, "{}", source),
        other => panic!("expected {} from {:?}, got {:?}", expected, source, other),
    }
}

fn check_const_error(source: &str, result: Result<FireCell, FireError>) {
    match result {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", source, value),
        Err(e) => {
            let text = format!("{}", e);
            assert!(
                text.contains("CannotMutateImmutable"),
                "{}: {}",
                source,
                text
            );
        }
    }
}

fn assert_int(body: &str, expected: isize) {
    check_int(body, run(body), expected);
}

fn assert_const_error(body: &str) {
    check_const_error(body, run(body));
}

/// Every kind of mutable container holding `VALUE`, as (setup, place): by
/// construction and by assignment.
const PLACES: [(&str, &str); 14] = [
    ("var w = [VALUE];", "w[0]"),
    ("var w = [0]; w[0] = VALUE;", "w[0]"),
    (r#"var m = {"k" = VALUE};"#, r#"m["k"]"#),
    (r#"var m = {}; m["k"] = VALUE;"#, r#"m["k"]"#),
    ("type P { var x; } var o = P:{x = VALUE};", "o.x"),
    ("type P { var x; } var o = P:{}; o.x = VALUE;", "o.x"),
    ("type P { var x = VALUE; } var o = P:{};", "o.x"),
    (
        "type P { var x = VALUE; } type Q : P { var y; } var o = Q:{};",
        "o.x",
    ),
    ("type P { var x = VALUE; } var o = (P:{}) as P;", "o.x"),
    ("type T { var x = VALUE; }", "T.x"),
    ("type T { var x; } T.x = VALUE;", "T.x"),
    (r#"type T { var x; } T["x"] = VALUE;"#, r#"T["x"]"#),
    ("mod n { var x = VALUE; }", "n:x"),
    ("mod n { var x = 0; } n:x = VALUE;", "n:x"),
];

/// Fills `body` for each place: `@` is the place, `VALUE` is `value`.
fn for_each_place(value: &str, body: &str, check: impl Fn(&str)) {
    for (setup, place) in PLACES {
        check(&format!(
            "{} {}",
            setup.replace("VALUE", value),
            body.replace('@', place)
        ));
    }
}

#[test]
fn a_const_value_stays_read_only_in_every_container() {
    for write in ["@[0] = 9;", "@[0] += 1;", "@[0]++;", "@[0]--;"] {
        for_each_place("c[0]", &format!("{} return 0;", write), |body| {
            assert_const_error(body)
        });
    }

    for_each_place("c[0]", "var a = @; a[0] = 9; return 0;", assert_const_error);
    // It can be read, and the failed write changes nothing.
    for_each_place("c[0]", "return @[0] + c[0][0];", |body| assert_int(body, 2));
}

#[test]
fn the_place_can_be_reassigned() {
    for_each_place("c[0]", "@ = 5; return @;", |body| assert_int(body, 5));
    for_each_place("c[0]", "@ = 5; @ += 2; @++; return @;", |body| {
        assert_int(body, 8)
    });
    // From const to mutable, back to const, and to mutable again.
    for_each_place("c[0]", "@ = [3]; @[0] = 4; return @[0];", |body| {
        assert_int(body, 4)
    });
    for_each_place(
        "c[0]",
        "@ = [3]; @ = c[0]; @[0] = 4; return 0;",
        assert_const_error,
    );
    for_each_place(
        "c[0]",
        "@ = c[2]; @ = c[0]; @ = [3]; @[0]++; return @[0] * 10 + c[0][0];",
        |body| assert_int(body, 41),
    );
}

#[test]
fn nested_values_are_read_only_at_any_depth() {
    for_each_place("c[2]", "@[0][0] = 9; return 0;", assert_const_error);
    for_each_place("c[2]", "@[0] = 9; return 0;", assert_const_error);
    for_each_place("[[c[0]]]", "@[0][0][0] = 9; return 0;", assert_const_error);
    // The mutable containers around it stay mutable.
    for_each_place("[[c[0]]]", "@[0][0] = 9; return @[0][0];", |body| {
        assert_int(body, 9)
    });
    for_each_place("[[c[0]]]", "@[0] = 9; return @[0];", |body| {
        assert_int(body, 9)
    });
}

#[test]
fn scalars_are_never_read_only() {
    for_each_place("c[1]", "@ += 1; @++; return @ * 10 + c[1];", |body| {
        assert_int(body, 97)
    });
    for_each_place("c[1]", "var a = @; a = 3; return a;", |body| {
        assert_int(body, 3)
    });
    // A const scalar, not only an item of a const container.
    for_each_place("k", "@ = 5; return @;", |body| {
        assert_int(&format!("const k = 4; {}", body), 5)
    });
}

#[test]
fn values_that_did_not_come_from_a_const_stay_mutable() {
    for_each_place("[[1]]", "@[0][0] = 9; @[0][0]++; return @[0][0];", |body| {
        assert_int(body, 10)
    });
    for_each_place("v", "@[0][0] = 9; return v[0][0];", |body| {
        assert_int(&format!("var v = [[1]]; {}", body), 9)
    });
}

#[test]
fn a_const_container_makes_everything_read_only() {
    for body in [
        "const w = [[1]]; w[0][0] = 9; return 0;",
        "const w = [[1]]; w[0] = 9; return 0;",
        "type P { var x; } const o = P:{x = c[0]}; o.x = 5; return 0;",
        "type P { var x; } const o = P:{x = [1]}; o.x[0] = 5; return 0;",
        "var v = [1]; const w = [v]; w[0][0] = 9; return 0;",
    ] {
        assert_const_error(body);
    }
}

#[test]
fn declared_const_fields_cannot_be_reassigned() {
    for value in ["1", "[1]", "c[0]", "c[1]"] {
        for (declaration, place) in [
            ("type P { const x = VALUE; } var o = P:{};", "o.x"),
            ("type P { const x = VALUE; }", "P.x"),
            ("type P { const x = VALUE; }", r#"P["x"]"#),
            (
                "type P { const x = VALUE; } type Q : P { var y; } var o = Q:{};",
                "o.x",
            ),
            ("type P { const x = VALUE; } var o = (P:{}) as P;", "o.x"),
            ("mod n { const x = VALUE; }", "n:x"),
        ] {
            let declaration = declaration.replace("VALUE", value);

            assert_const_error(&format!("{} {} = 5; return 0;", declaration, place));
        }

        assert_const_error(&format!(
            "type P {{ const x = {}; }} var o = P:{{x = 5}}; return 0;",
            value
        ));
    }

    // The value of a const field is read only too, as for a const member.
    assert_const_error("type P { const x = [1]; } var o = P:{}; o.x[0] = 5; return 0;");
    assert_const_error("mod n { const x = [1]; } n:x[0] = 5; return 0;");
}

#[test]
fn a_sub_type_can_replace_a_field_that_holds_a_const_value() {
    assert_int(
        "type P { var x = c[0]; } type Q : P { var x = 3; } var o = Q:{}; o.x++; return o.x;",
        4,
    );
    // With two super types, the last one gives the field.
    assert_int(
        "type A { var x = c[0]; } type B { var x = [3]; } type Q : A, B { }
         var o = Q:{}; o.x[0] = 4; o.x = o.x[0] + 1; return o.x;",
        5,
    );
    assert_const_error(
        "type A { var x = c[0]; } type B { const x = c[0]; } type Q : A, B { }
         var o = Q:{}; o.x = 4; return 0;",
    );
}

#[test]
fn variadic_parameters() {
    let g = "var g = func(all...) { all[0][0] = 9; return 1; };";
    let set = "var g = func(all...) { all[0] = 9; return all[0]; };";
    let after = "var g = func(first, all...) { all[0][0] = 9; return 1; };";

    for call in ["g(c[0])", "g(c...)", "g([c[0]]...)", "g(c[0], 1)"] {
        assert_const_error(&format!("{} {}; return 0;", g, call));
        assert_int(
            &format!("{} return (try {} else -1) + c[0][0];", g, call),
            0,
        );
        // The vector of arguments itself is new and mutable.
        assert_int(&format!("{} return {};", set, call), 9);
    }

    assert_const_error(&format!("{} g(0, c[0]); return 0;", after));
    assert_const_error(&format!("{} var a = [0, c[0]]; g(a...); return 0;", after));

    // Arguments that did not come from a const.
    for call in ["g(v[0])", "g(v...)"] {
        assert_int(
            &format!("{} var v = [[1]]; {}; return v[0][0];", g, call),
            9,
        );
    }

    let method = "type P { func g(self, all...) { all[0][0] = 9; } } var o = P:{};";
    assert_const_error(&format!("{} o.g(c[0]); return 0;", method));
    assert_const_error(&format!("{} o.g(c...); return 0;", method));
}

#[test]
fn for_each_over_a_mutable_container() {
    assert_const_error("var w = [c[0]]; for each v in w { v[0] = 9; } return 0;");
    assert_const_error("var w = [c[0]]; for each i, v in w { w[i][0] = 9; } return 0;");
    assert_int(
        "var w = [c[0], c[0]]; for each i, v in w { w[i] = i; } return w[0] * 10 + w[1];",
        1,
    );
    assert_int(
        r#"var m = {"a" = [1]}; for each k, v in m { m[k][0] = 9; } return m["a"][0];"#,
        9,
    );
    assert_const_error(
        "var g = func(all...) { for each v in all { v[0] = 9; } }; g(c...); return 0;",
    );
}

#[test]
fn through_functions_and_returns() {
    assert_const_error("var f = func(w) { w[0][0] = 9; }; f([c[0]]); return 0;");
    assert_const_error("var f = func(v) { return [v]; }; var w = f(c[0]); w[0][0] = 9; return 0;");
    assert_const_error("var f = func(w) { return w[0]; }; f([c[0]])[0] = 9; return 0;");
    assert_int(
        "var f = func(v) { return [v]; }; var w = f(c[0]); w[0] = 5; return w[0];",
        5,
    );
    assert_int(
        "var f = func(w) { return w[0]; }; var v = [[1]]; f(v)[0] = 9; return v[0][0];",
        9,
    );
}

#[test]
fn global_containers_in_program_mode() {
    let globals = r#"
        const c = [[1]];
        const k = 4;
        type P { var x; const y = 1; }
        mod n { var x = 0; const y = 1; }
        var w = [c[0]];
        var m = {"k" = c[0]};
        var o = P:{x = c[0]};
    "#;
    let program = |body: &str| format!("{} func main() {{ {} }}", globals, body);

    for place in ["w[0]", r#"m["k"]"#, "o.x"] {
        let source = program(&format!("{}[0] = 9; return 0;", place));
        check_const_error(&source, run_program(&source));

        for value in ["5", "k + 1"] {
            let source = program(&format!("{0} = {1}; return {0};", place, value));
            check_int(&source, run_program(&source), 5);
        }
    }

    let source = program("n:x = c[0]; n:x[0] = 9; return 0;");
    check_const_error(&source, run_program(&source));
    let source = program("n:x = c[0]; n:x = k; n:x++; return n:x;");
    check_int(&source, run_program(&source), 5);

    for write in ["o.y = 2;", "n:y = 2;", "P.y = 2;"] {
        let source = program(&format!("{} return 0;", write));
        check_const_error(&source, run_program(&source));
    }
}

/// The record of read-only values survives a collection and is dropped with
/// the object it belongs to.
#[test]
fn garbage_collection_keeps_the_distinction() {
    let mut env = FireEnv::new();
    env.set_garbage_collector_interval(std::time::Duration::ZERO);

    let source = "return func() {
        const c = [[1]];
        type P { var x; }
        var write = func(o) { o.x[0] = 9; return 1; };
        var o = P:{x = c[0]};
        for (var i = 0; i < 50; i++) { var temporary = P:{x = c[0]}; }
        if (try write(o) else 0) == 1 { return -1; }
        o.x = 5;
        return o.x;
    };";

    match env.run_function_from_source(source, vec![], 0) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(5)), "{:?}", cell),
        Err(e) => panic!("failed: {}", e),
    }
}

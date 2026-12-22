//! `const` protects a name, a field or a member, never the value: a value
//! stored in any container, passed or returned is the same value, and it can
//! change unless it is frozen (then no reference to it can change it).

mod common;

use common::*;
use fire::core::*;

/// `c` is const and mutable inside, `f` holds the same values, frozen.
fn with_values(body: &str) -> String {
    format!(
        "const c = [[1], 7, [[2]]]; var f = freeze([[1], 7, [[2]]]); {}",
        body
    )
}

fn int(body: &str, expected: isize) {
    assert_int(&with_values(body), expected);
}

fn frozen_vector(body: &str) {
    assert_frozen(&with_values(body), "vector");
}

fn const_field(body: &str) {
    assert_const_field(&with_values(body));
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
fn a_value_is_shared_and_mutable_in_every_container() {
    for (write, expected) in [
        ("@[0] = 9;", 9),
        ("@[0] += 1;", 2),
        ("@[0]++;", 2),
        ("@[0]--;", 0),
        ("var a = @; a[0] = 9;", 9),
    ] {
        for_each_place("c[0]", &format!("{} return c[0][0];", write), |body| {
            int(body, expected)
        });
    }

    for_each_place("c[0]", "return @[0] + c[0][0];", |body| int(body, 2));
}

#[test]
fn a_frozen_value_stays_frozen_in_every_container() {
    for write in [
        "@[0] = 9;",
        "@[0] += 1;",
        "@[0]++;",
        "@[0]--;",
        "var a = @; a[0] = 9;",
    ] {
        for_each_place("f[0]", &format!("{} return 0;", write), frozen_vector);
    }

    // It can be read.
    for_each_place("f[0]", "return @[0] + f[0][0];", |body| int(body, 2));
}

#[test]
fn the_place_can_be_reassigned() {
    for value in ["c[0]", "f[0]"] {
        for_each_place(value, "@ = 5; return @;", |body| int(body, 5));
        for_each_place(value, "@ = 5; @ += 2; @++; return @;", |body| int(body, 8));
        for_each_place(value, "@ = [3]; @[0] = 4; return @[0];", |body| {
            int(body, 4)
        });
    }

    for_each_place(
        "c[0]",
        "@ = [3]; @ = c[0]; @[0] = 4; return c[0][0];",
        |body| int(body, 4),
    );
    for_each_place(
        "f[0]",
        "@ = [3]; @ = f[0]; @[0] = 4; return 0;",
        frozen_vector,
    );
    for_each_place(
        "f[0]",
        "@ = f[2]; @ = f[0]; @ = [3]; @[0]++; return @[0] * 10 + f[0][0];",
        |body| int(body, 41),
    );
}

#[test]
fn nested_values() {
    for_each_place("c[2]", "@[0][0] = 9; return c[2][0][0];", |body| {
        int(body, 9)
    });
    for_each_place("c[2]", "@[0] = 9; return c[2][0];", |body| int(body, 9));
    for_each_place("[[c[0]]]", "@[0][0][0] = 9; return c[0][0];", |body| {
        int(body, 9)
    });

    for_each_place("f[2]", "@[0][0] = 9; return 0;", frozen_vector);
    for_each_place("f[2]", "@[0] = 9; return 0;", frozen_vector);
    for_each_place("[[f[0]]]", "@[0][0][0] = 9; return 0;", frozen_vector);
    // The containers around a frozen value stay mutable.
    for_each_place("[[f[0]]]", "@[0][0] = 9; return @[0][0];", |body| {
        int(body, 9)
    });
    for_each_place("[[f[0]]]", "@[0] = 9; return @[0];", |body| int(body, 9));
}

#[test]
fn scalars_are_copies() {
    for value in ["c[1]", "f[1]"] {
        for_each_place(
            value,
            &format!("@ += 1; @++; return @ * 10 + {};", value),
            |body| int(body, 97),
        );
        for_each_place(value, "var a = @; a = 3; return a;", |body| int(body, 3));
    }

    // A const scalar, not only an item of a container.
    for_each_place("k", "@ = 5; return @ * 10 + k;", |body| {
        int(&format!("const k = 4; {}", body), 54)
    });
}

#[test]
fn new_values_are_mutable() {
    for_each_place("[[1]]", "@[0][0] = 9; @[0][0]++; return @[0][0];", |body| {
        int(body, 10)
    });
    for_each_place("v", "@[0][0] = 9; return v[0][0];", |body| {
        int(&format!("var v = [[1]]; {}", body), 9)
    });
}

#[test]
fn the_content_of_a_const_container_is_mutable() {
    for (body, expected) in [
        ("const w = [[1]]; w[0][0] = 9; return w[0][0];", 9),
        ("const w = [[1]]; w[0] = 9; return w[0];", 9),
        (
            "type P { var x; } const o = P:{x = c[0]}; o.x = 5; return o.x;",
            5,
        ),
        (
            "type P { var x; } const o = P:{x = [1]}; o.x[0] = 5; return o.x[0];",
            5,
        ),
        ("var v = [1]; const w = [v]; w[0][0] = 9; return v[0];", 9),
    ] {
        int(body, expected);
    }

    // The same writes, when the container is frozen.
    for body in [
        "const w = freeze([[1]]); w[0][0] = 9; return 0;",
        "const w = freeze([[1]]); w[0] = 9; return 0;",
        "type P { var x; } const o = freeze(P:{x = [1]}); o.x[0] = 5; return 0;",
        "var v = [1]; const w = freeze([v]); v[0] = 9; return 0;",
    ] {
        frozen_vector(body);
    }
    assert_frozen(
        "type P { var x; } const o = freeze(P:{x = 1}); o.x = 5; return 0;",
        "object",
    );
}

#[test]
fn declared_const_fields_cannot_be_reassigned() {
    for value in ["1", "[1]", "c[0]", "c[1]", "f[0]"] {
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
            ("mod n { const x = VALUE; }", r#"n["x"]"#),
        ] {
            let declaration = declaration.replace("VALUE", value);

            const_field(&format!("{} {} = 5; return 0;", declaration, place));
        }

        const_field(&format!(
            "type P {{ const x = {}; }} var o = P:{{x = 5}}; return 0;",
            value
        ));
    }

    for write in ["o.x += 1;", "o.x++;", "o.x--;", "n:x += 1;", "n:x++;"] {
        const_field(&format!(
            "type P {{ const x = 1; }} var o = P:{{}}; mod n {{ const x = 1; }} {} return 0;",
            write
        ));
    }
}

#[test]
fn the_content_of_a_const_field_is_mutable() {
    int(
        "type P { const x = [1]; } var o = P:{}; o.x[0] = 5; return o.x[0];",
        5,
    );
    int("mod n { const x = [1]; } n:x[0] = 5; return n:x[0];", 5);
    frozen_vector("type P { const x = freeze([1]); } var o = P:{}; o.x[0] = 5; return 0;");
    frozen_vector("mod n { const x = freeze([1]); } n:x[0] = 5; return 0;");
}

/// Reading a const field gives the plain value: storing it elsewhere does not
/// make the new place const.
#[test]
fn const_does_not_travel_with_the_value() {
    let origins = "type K { const x = [1]; } const k = K:{}; mod kn { const x = [1]; }";

    for read in ["k.x", "K.x", "kn:x", "c[0]"] {
        for_each_place(read, "@[0] = 3; @ = 5; @++; return @;", |body| {
            int(&format!("{} {}", origins, body), 6)
        });
    }
}

#[test]
fn a_sub_type_can_replace_a_field() {
    for value in ["c[0]", "f[0]"] {
        int(
            &format!(
                "type P {{ var x = {}; }} type Q : P {{ var x = 3; }} var o = Q:{{}}; o.x++; return o.x;",
                value
            ),
            4,
        );
        // With two super types, the last one gives the field.
        int(
            &format!(
                "type A {{ var x = {}; }} type B {{ var x = [3]; }} type Q : A, B {{ }}
                 var o = Q:{{}}; o.x[0] = 4; o.x = o.x[0] + 1; return o.x;",
                value
            ),
            5,
        );
    }
    const_field(
        "type A { var x = c[0]; } type B { const x = c[0]; } type Q : A, B { }
         var o = Q:{}; o.x = 4; return 0;",
    );
}

#[test]
fn variadic_parameters() {
    let g = "var g = func(all...) { all[0][0] = 9; return 1; };";
    let set = "var g = func(all...) { all[0] = 9; return all[0]; };";
    let after = "var g = func(first, all...) { all[0][0] = 9; return 1; };";

    for call in ["g(@[0])", "g(@...)", "g([@[0]]...)", "g(@[0], 1)"] {
        let mutable = call.replace('@', "c");
        let frozen = call.replace('@', "f");

        int(&format!("{} {}; return c[0][0];", g, mutable), 9);
        frozen_vector(&format!("{} {}; return 0;", g, frozen));
        int(
            &format!("{} return (try {} else -1) + f[0][0];", g, frozen),
            0,
        );
        // The vector of arguments itself is new and mutable.
        int(&format!("{} return {};", set, mutable), 9);
        int(&format!("{} return {};", set, frozen), 9);
    }

    int(&format!("{} g(0, c[0]); return c[0][0];", after), 9);
    int(
        &format!("{} var a = [0, c[0]]; g(a...); return c[0][0];", after),
        9,
    );
    frozen_vector(&format!("{} g(0, f[0]); return 0;", after));
    frozen_vector(&format!("{} var a = [0, f[0]]; g(a...); return 0;", after));

    for call in ["g(v[0])", "g(v...)"] {
        int(
            &format!("{} var v = [[1]]; {}; return v[0][0];", g, call),
            9,
        );
    }

    let method = "type P { func g(self, all...) { all[0][0] = 9; } } var o = P:{};";
    for call in ["o.g(@[0])", "o.g(@...)"] {
        int(
            &format!("{} {}; return c[0][0];", method, call.replace('@', "c")),
            9,
        );
        frozen_vector(&format!("{} {}; return 0;", method, call.replace('@', "f")));
    }
}

#[test]
fn for_each_over_a_container() {
    int(
        "var w = [c[0]]; for each v in w { v[0] = 9; } return c[0][0];",
        9,
    );
    int(
        "var w = [c[0]]; for each i, v in w { w[i][0] = 9; } return c[0][0];",
        9,
    );
    frozen_vector("var w = [f[0]]; for each v in w { v[0] = 9; } return 0;");
    frozen_vector("var w = [f[0]]; for each i, v in w { w[i][0] = 9; } return 0;");
    int(
        "var w = [f[0], c[0]]; for each i, v in w { w[i] = i; } return w[0] * 10 + w[1];",
        1,
    );
    int(
        r#"var m = {"a" = [1]}; for each k, v in m { m[k][0] = 9; } return m["a"][0];"#,
        9,
    );
    // An item stored somewhere else is the same value.
    int(
        "var xs = [[1]]; var w = [0]; for each v in xs { w[0] = v; } w[0][0] = 9; return xs[0][0];",
        9,
    );

    let each = "var g = func(all...) { for each v in all { v[0] = 9; } };";
    int(
        &format!("{} g(c[0], c[2]); return c[0][0] + c[2][0];", each),
        18,
    );
    frozen_vector(&format!("{} g(f[0]); return 0;", each));
}

#[test]
fn through_functions_and_returns() {
    let write = "var g = func(w) { w[0][0] = 9; };";
    int(&format!("{} g([c[0]]); return c[0][0];", write), 9);
    frozen_vector(&format!("{} g([f[0]]); return 0;", write));

    let wrap = "var g = func(v) { return [v]; };";
    int(
        &format!("{} var w = g(c[0]); w[0][0] = 9; return c[0][0];", wrap),
        9,
    );
    frozen_vector(&format!("{} var w = g(f[0]); w[0][0] = 9; return 0;", wrap));
    int(
        &format!("{} var w = g(f[0]); w[0] = 5; return w[0];", wrap),
        5,
    );

    let item = "var g = func(w) { return w[0]; };";
    int(&format!("{} g([c[0]])[0] = 9; return c[0][0];", item), 9);
    frozen_vector(&format!("{} g([f[0]])[0] = 9; return 0;", item));
    int(
        &format!("{} var v = [[1]]; g(v)[0] = 9; return v[0][0];", item),
        9,
    );
}

/// A string changes in place, so a const string is one shared value too, not a
/// text copied to each place its name is used.
#[test]
fn const_strings_are_values() {
    for body in [
        r#"const s = "ab"; s[0] = "x"; return s == "xb";"#,
        r#"const s = "ab"; var t = s; t[0] = "x"; return s == "xb";"#,
        r#"const s = "ab"; const v = [s]; v[0][0] = "x"; return s == "xb";"#,
    ] {
        assert!(matches!(run(body), Ok(FireCell::Bool(true))), "{}", body);
    }
    assert_const_name(r#"const s = "ab"; s = "x"; return 0;"#);
}

#[test]
fn global_containers_in_program_mode() {
    let globals = r#"
        const c = [[1]];
        const f = freeze([[1]]);
        const k = 4;
        type P { var x; const y = 1; }
        mod n { var x = 0; const y = 1; }
        var w = [VALUE];
        var m = {"k" = VALUE};
        var o = P:{x = VALUE};
    "#;
    let program = |value: &str, body: &str| {
        format!(
            "{} func main() {{ {} }}",
            globals.replace("VALUE", value),
            body
        )
    };

    for place in ["w[0]", r#"m["k"]"#, "o.x"] {
        let write = format!("{}[0] = 9; return c[0][0];", place);
        assert_program_int(&program("c[0]", &write), 9);
        assert_program_error(&program("f[0]", &write), &frozen("vector"));

        for origin in ["c[0]", "f[0]"] {
            for value in ["5", "k + 1"] {
                let body = format!("{0} = {1}; return {0};", place, value);
                assert_program_int(&program(origin, &body), 5);
            }
        }
    }

    assert_program_int(&program("0", "n:x = c[0]; n:x[0] = 9; return c[0][0];"), 9);
    assert_program_error(
        &program("0", "n:x = f[0]; n:x[0] = 9; return 0;"),
        &frozen("vector"),
    );
    assert_program_int(&program("0", "n:x = f[0]; n:x = k; n:x++; return n:x;"), 5);

    for write in ["o.y = 2;", "n:y = 2;", "P.y = 2;"] {
        assert_program_error(&program("0", &format!("{} return 0;", write)), CONST_FIELD);
    }
}

/// Const fields and frozen values survive a collection.
#[test]
fn garbage_collection_keeps_both() {
    let mut env = FireEnv::new();
    env.set_garbage_collector_interval(std::time::Duration::ZERO);
    let unit = freeze_unit(&mut env);

    let source = "return func() {
        const f = freeze([[1]]);
        type P { var x; const y = 1; }
        var write = func(o) { o.x[0] = 9; return 1; };
        var assign = func(o) { o.y = 9; return 1; };
        var o = P:{x = f[0]};
        for (var i = 0; i < 50; i++) { var temporary = P:{x = f[0]}; }
        if (try write(o) else 0) == 1 { return -1; }
        if (try assign(o) else 0) == 1 { return -2; }
        o.x = 5;
        return o.x;
    };";

    match env.run_function_from_source_using(source, &unit, vec![], 0) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(5)), "{:?}", cell),
        Err(e) => panic!("failed: {}", e),
    }
}

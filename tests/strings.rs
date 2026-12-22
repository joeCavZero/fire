//! Strings are immutable: they are read by index and never written. New ones
//! are built with `..`.

mod common;

use common::*;
use fire::core::*;
use fire::optimizer::constant_propagation::can_propagate_literal;
use fire::parser::*;

fn assert_true(body: &str) {
    match run(body) {
        Ok(FireCell::Bool(true)) => {}
        other => panic!("expected true from {:?}, got {:?}", body, other),
    }
}

/// Every write by index, `@` being the string.
const WRITES: [&str; 11] = [
    r#"@[0] = "x";"#,
    r#"@[0] = "long";"#,
    "@[0] = 1;",
    r#"@[0] += "x";"#,
    "@[0] -= 1;",
    "@[0] *= 2;",
    "@[0]++;",
    "@[0]--;",
    // Whatever the index is.
    r#"@[99] = "x";"#,
    r#"@[0 - 1] += "x";"#,
    r#"@["k"] = "x";"#,
];

#[test]
fn a_string_cannot_be_written_by_index() {
    for (setup, place) in [
        (r#"var s = "abc";"#, "s"),
        (r#"const s = "abc";"#, "s"),
        (r#"var s = "a" .. "bc";"#, "s"),
        (r#"var s = freeze("abc");"#, "s"),
        (r#"var v = ["abc"];"#, "v[0]"),
        (r#"var v = freeze(["abc"]);"#, "v[0]"),
        (r#"var m = {"k" = "abc"};"#, r#"m["k"]"#),
        (r#"type P { var x; } var o = P:{x = "abc"};"#, "o.x"),
        (r#"type T { const x = "abc"; }"#, "T.x"),
        (r#"mod n { var x = "abc"; }"#, "n:x"),
    ] {
        for write in WRITES {
            assert_error(
                &format!("{} {} return 0;", setup, write.replace('@', place)),
                STRING,
            );
        }
    }

    // In a multiple assignment, a parameter and a loop.
    assert_error(
        r#"var s = "ab"; var a = 0; a, s[0] = 1, "x"; return 0;"#,
        STRING,
    );
    assert_error(
        r#"var g = func(p) { p[0] = "x"; }; g("ab"); return 0;"#,
        STRING,
    );
    assert_error(r#"for each s in ["ab"] { s[0] = "x"; } return 0;"#, STRING);
    for write in WRITES {
        assert_program_error(
            &format!(
                r#"var s = "abc"; func main() {{ {} return 0; }}"#,
                write.replace('@', "s")
            ),
            STRING,
        );
    }
}

#[test]
fn a_refused_write_changes_nothing() {
    assert_true(
        r#"var s = "ab"; var g = func(p) { p[0] = "x"; return 1; };
           var r = try g(s) else 5; return (r == 5) & (s == "ab");"#,
    );
}

#[test]
fn strings_are_read_by_index() {
    assert_true(r#"var s = "abc"; return (s[0] == "a") & (s[2] == "c");"#);
    assert_true(r#"const s = "abc"; return s[1] .. s[0] == "ba";"#);
    assert_true(r#"var v = freeze(["abc"]); return v[0][1] == "b";"#);
    assert_error(r#"var s = "abc"; return s[3];"#, "IndexOutOfBounds");
}

#[test]
fn concatenation_builds_a_new_string() {
    assert_true(r#"var s = "a"; var t = s; s = s .. "x"; return (s == "ax") & (t == "a");"#);
    assert_true(r#"var v = ["a"]; v[0] = v[0] .. "x"; return v[0] == "ax";"#);
    assert_true(r#"var s = freeze("a"); s = s .. "x"; return s == "ax";"#);
    match run_program(r#"var s = "a"; func main() { s = s .. "x"; return s == "ax"; }"#) {
        Ok(FireCell::Bool(true)) => {}
        other => panic!("expected true, got {:?}", other),
    }
}

/// The place that holds a string is an ordinary place.
#[test]
fn an_item_that_holds_a_string_can_be_replaced() {
    assert_true(r#"var v = ["a"]; v[0] = "b"; return v[0] == "b";"#);
    assert_true(r#"var m = {"k" = "a"}; m["k"] = "b"; return m["k"] == "b";"#);
}

#[test]
fn const_strings_are_propagated() {
    assert!(can_propagate_literal(&FireLiteral::String("a".to_string())));
    assert_true(r#"const a = "x"; const b = a .. "y"; return b .. a == "xyx";"#);
}

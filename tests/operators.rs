//! Operators without implicit conversion, without native bitwise operators,
//! with strongly typed equality, and with chained ordering comparisons
//! (`a < b < c` means `a < b & b < c`, with `b` evaluated once).

use fire::core::*;
use fire::lexer::*;
use fire::parser::*;

fn script(source: &str) -> Result<FireAST, FireError> {
    parse_script(lex_source(source.to_string(), 0)?)
}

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

fn run_bool(body: &str) -> bool {
    match run(body) {
        Ok(FireCell::Bool(value)) => value,
        other => panic!("expected a bool from {:?}, got {:?}", body, other),
    }
}

fn run_f32(body: &str) -> f32 {
    match run(body) {
        Ok(FireCell::Float32(value)) => value,
        other => panic!("expected an f32 from {:?}, got {:?}", body, other),
    }
}

fn assert_runtime_error(body: &str, needle: &str) {
    match run(body) {
        Ok(value) => panic!(
            "expected {:?} to fail with {:?}, got {:?}",
            body, needle, value
        ),
        Err(e) => {
            let text = format!("{:?}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

fn ast_text(source: &str) -> String {
    match script(source) {
        Ok(ast) => format!("{:?}", ast),
        Err(e) => panic!("expected {:?} to parse, got {:?}", source, e),
    }
}

// ---------------------------------------------------------------------------
// No implicit conversion
// ---------------------------------------------------------------------------

#[test]
fn mixed_numeric_arithmetic_is_an_error() {
    assert_runtime_error("return 1 + 1.5;", "cannot apply '+' to int and f32");
    assert_runtime_error("return 2.0 * 3;", "cannot apply '*' to f32 and int");
    assert_runtime_error(
        "return 1 - (1 as uint);",
        "cannot apply '-' to int and uint",
    );
    assert_runtime_error(
        "return (1 as byte) + 1;",
        "cannot apply '+' to byte and int",
    );
    assert_runtime_error(
        "return (1 as f64) / 2.0;",
        "cannot apply '/' to f64 and f32",
    );
    assert_runtime_error("return 1 + 1.5;", "convert one side with 'as'");
}

#[test]
fn mixed_numeric_arithmetic_through_variables_is_an_error() {
    assert_runtime_error(
        "var a = 1; var b = 1.5; return a + b;",
        "cannot apply '+' to int and f32",
    );
    assert_runtime_error(
        "var a = 1; a += 0.5; return a;",
        "cannot apply '+' to int and f32",
    );
}

#[test]
fn explicit_conversion_with_as_works() {
    assert_eq!(run_f32("return 1 as f32 + 1.5;"), 2.5);
    assert_eq!(run_int("return 1 + 1.5 as int;"), 2);
    assert_eq!(run_int("var a = 2; var b = 3.0; return a * (b as int);"), 6);
}

#[test]
fn same_type_arithmetic_still_works() {
    assert_eq!(run_int("return 1 + 2 * 3 - 4 % 3;"), 6);
    assert_eq!(run_f32("return 1.5 + 2.5;"), 4.0);
    assert_eq!(run_int("return 2 ** 10;"), 1024);
}

#[test]
fn int_negative_exponent_does_not_become_a_float() {
    assert_runtime_error(
        "var n = -1; return 2 ** n;",
        "an int raised to a negative exponent is not an int",
    );
    assert_eq!(run_f32("var n = -1; return (2 as f32) ** (n as f32);"), 0.5);
}

#[test]
fn string_plus_is_an_error_pointing_to_concat() {
    assert_runtime_error(
        r#"return "a" + "b";"#,
        "cannot apply '+' to string and string; concatenate strings with '..'",
    );
    assert_runtime_error(
        r#"var s = "a"; return s + 1;"#,
        "cannot apply '+' to string and int; concatenate strings with '..'",
    );
}

#[test]
fn concat_joins_strings_only() {
    assert!(run_bool(r#"return "a" .. "b" == "ab";"#));
    assert!(run_bool(
        r#"var n = 1; return "n=" .. (n as string) == "n=1";"#
    ));
    assert_runtime_error("return 1 .. 2;", "cannot apply '..' to int and int");
    assert_runtime_error(r#"return "a" .. 1;"#, "cannot apply '..' to string and int");
}

#[test]
fn mixed_numeric_equality_and_ordering_are_errors() {
    assert_runtime_error("return 1 == 1.0;", "cannot apply '==' to int and f32");
    assert_runtime_error(
        "return 1 != (1 as uint);",
        "cannot apply '!=' to int and uint",
    );
    assert_runtime_error("return 1 < 1.5;", "cannot apply '<' to int and f32");
    assert_runtime_error("return 2.0 >= 1;", "cannot apply '>=' to f32 and int");
    assert!(run_bool("return 1 as f32 == 1.0;"));
    assert!(run_bool("return 1 < 1.5 as int + 1;"));
}

#[test]
fn equality_between_different_types_is_an_error() {
    assert_runtime_error("return 1 == 1.0;", "cannot apply '==' to int and f32");
    assert_runtime_error(
        r#"return 1 == "1";"#,
        "cannot compare int and string with '=='",
    );
    assert_runtime_error("return true == 1;", "cannot compare bool and int with '=='");
    assert_runtime_error(
        r#"return "a" != false;"#,
        "cannot compare string and bool with '!='",
    );
    assert_runtime_error(
        r#"var t = int; return t == "int";"#,
        "cannot compare type and string with '=='",
    );
    assert_runtime_error(
        r#"var a = 1; var b = "1"; return a == b;"#,
        "cannot compare int and string with '=='",
    );
}

#[test]
fn equality_with_nil_is_allowed_for_any_value() {
    assert!(!run_bool("return 1 == nil;"));
    assert!(run_bool("return 1 != nil;"));
    assert!(!run_bool(r#"return nil == "a";"#));
    assert!(run_bool("return nil == nil;"));
    assert!(!run_bool("return nil != nil;"));
    assert!(!run_bool("return [1] == nil;"));
    assert!(run_bool(r#"return {"a" = 1} != nil;"#));
    assert!(!run_bool("var f = func() { return 1; }; return f == nil;"));
    assert!(run_bool("type P { var x; } return P:{x = 1} != nil;"));
    assert!(run_bool("var x; return x == nil;"));
}

#[test]
fn match_arms_use_the_same_equality() {
    assert_eq!(
        run_int("var x = 2; match x { 1 { return 10; } 2 { return 20; } else { return 0; } }"),
        20
    );
    assert_eq!(
        run_int("var x; match x { 1 { return 10; } nil { return 30; } else { return 0; } }"),
        30
    );
    assert_runtime_error(
        r#"var x = 2; match x { "2" { return 1; } else { return 0; } }"#,
        "cannot compare int and string with '=='",
    );
}

#[test]
fn equality_of_same_types_still_works() {
    assert!(run_bool("return 1 == 1;"));
    assert!(run_bool(r#"return "a" != "b";"#));
    assert!(run_bool("return true == true;"));
    assert!(run_bool("return 2u == 2u;"));
    assert!(run_bool("var t = int; return t == int;"));
}

#[test]
fn ordering_unrelated_values_is_an_error() {
    assert_runtime_error(r#"return 1 < "a";"#, "cannot apply '<' to int and string");
    assert_runtime_error("return true > false;", "cannot apply '>' to bool and bool");
}

#[test]
fn optimizer_does_not_fold_mixed_literals() {
    // Constant folding must leave mixed operands for the runtime to reject.
    assert_runtime_error("const a = 1; const b = 2.0; return a + b;", "int and f32");
}

// ---------------------------------------------------------------------------
// No native bitwise operators
// ---------------------------------------------------------------------------

#[test]
fn and_or_are_bool_only() {
    assert_runtime_error(
        "return 1 & 2;",
        "cannot apply '&' to int and int; '&' and '|' only combine bools (there are no bitwise operators)",
    );
    assert_runtime_error("return 1 | 2;", "cannot apply '|' to int and int");
    assert!(run_bool("return true & !false;"));
    assert!(run_bool("return false | true;"));
}

#[test]
fn bitwise_symbols_are_not_operators() {
    for source in [
        "return 1 ^ 2;",
        "return ~1;",
        "return 1 << 2;",
        "return 1 >> 2;",
    ] {
        assert!(script(source).is_err(), "{:?} should not parse", source);
    }
}

// ---------------------------------------------------------------------------
// Chained comparisons
// ---------------------------------------------------------------------------

#[test]
fn chain_parses_as_one_node() {
    let text = ast_text("return 1 < 2 <= 3 > 0;");
    assert!(text.contains("ComparisonChain"), "{}", text);
    assert_eq!(text.matches("ComparisonChain").count(), 1, "{}", text);

    let single = ast_text("return 1 < 2;");
    assert!(!single.contains("ComparisonChain"), "{}", single);

    let grouped = ast_text("return (1 < 2) == true;");
    assert!(!grouped.contains("ComparisonChain"), "{}", grouped);

    // Only <, <=, >, >= chain: `==` / `!=` around them are ordinary operators.
    let mixed = ast_text("return 1 < 2 == true;");
    assert!(!mixed.contains("ComparisonChain"), "{}", mixed);
}

#[test]
fn ordering_binds_tighter_than_equality() {
    // `1 < 2 == true` is `(1 < 2) == true`, as in C, Java, Rust and JS.
    assert!(run_bool("return 1 < 2 == true;"));
    assert!(run_bool("return 2 < 1 == false;"));
    assert!(run_bool("return true == 1 < 2;"));
    assert!(run_bool("return 1 < 2 != 2 < 1;"));
    assert!(run_bool("return 1 < 2 < 3 == true;"));
    assert!(run_bool("return false != 3 > 2 >= 2;"));

    // `(a < b) == (c > d)`: the equality's left operand (printed before its
    // operator) holds `<`, its right operand holds `>`.
    let text = ast_text("return a < b == c > d;");
    let less = text.find("operator: LessThan").expect("'<'");
    let equals = text.find("operator: Equals").expect("'=='");
    let greater = text.find("operator: GreaterThan").expect("'>'");
    assert!(less < equals && equals < greater, "{}", text);
    assert!(!text.contains("ComparisonChain"), "{}", text);
}

#[test]
fn equality_does_not_chain() {
    for (source, column) in [
        ("return 1 == 1 == 1;", 15),
        ("return 1 != 2 != 1;", 15),
        ("return 1 == 1 != true;", 15),
        ("return a < b == c == d;", 19),
        ("return x & 1 == 1 == 1;", 19),
    ] {
        let text = match script(source) {
            Ok(ast) => panic!("expected {:?} to fail, got {:?}", source, ast),
            Err(e) => format!("{:?}", e),
        };

        assert!(
            text.contains("equality comparisons do not chain"),
            "{}",
            text
        );
        assert!(
            text.contains(&format!("line: 1, column: Some({}) }}", column)),
            "expected column {} for {:?}: {}",
            column,
            source,
            text
        );
    }

    // Parenthesized, the result of one equality is compared with another value.
    assert!(run_bool("return (1 == 1) == true;"));
    assert!(run_bool("return 1 == 1 & 1 == 1;"));
}

#[test]
fn chain_binds_tighter_than_logical_operators() {
    let text = ast_text("return a < b < c & d == e;");
    assert_eq!(text.matches("ComparisonChain").count(), 1, "{}", text);
    assert!(run_bool("return 1 < 2 < 3 & 4 == 4;"));
    assert!(run_bool("return 3 < 2 < 1 || 1 + 1 == 4 / 2;"));
}

#[test]
fn chain_means_pairwise_and() {
    assert!(run_bool("return 1 < 2 < 3;"));
    assert!(!run_bool("return 1 < 3 < 2;"));
    assert!(!run_bool("return 3 > 2 > 2;"));
    assert!(run_bool("return 3 > 2 >= 2;"));
    assert!(run_bool("return 1 <= 1 < 2 <= 2 < 3;"));
    assert!(!run_bool("return 1 <= 1 < 2 <= 2 < 2;"));
}

#[test]
fn chain_mixes_every_ordering_operator() {
    assert!(run_bool("return 1 < 2 <= 2 > 0 >= 0 <= 5;"));
    assert!(!run_bool("return 1 < 2 <= 2 > 3 >= 0;"));
}

#[test]
fn chain_works_with_runtime_values() {
    let body = "
        var count = 0;
        for (var i = 0; i < 10; i++) {
            if 2 <= i < 7 { count++; }
        }
        return count;
    ";
    assert_eq!(run_int(body), 5);

    assert!(run_bool(
        r#"var a = "a"; var b = "b"; return a < b <= "b";"#
    ));
    assert!(run_bool("var lo = 1.0; var x = 1.5; return lo < x < 2.0;"));
}

#[test]
fn chain_evaluates_each_operand_once() {
    let body = r#"
        var o = {"calls" = 0};
        var mid = func(o) { o["calls"]++; return 2; };
        var ok = 1 < mid(o) < 3;
        if ok { return o["calls"] * 10 + 1; }
        return o["calls"] * 10;
    "#;
    assert_eq!(run_int(body), 11);

    let long = r#"
        var o = {"calls" = 0};
        var next = func(o) { o["calls"]++; return o["calls"]; };
        var ok = 0 < next(o) < next(o) < next(o) <= 3;
        if ok { return o["calls"] * 10 + 1; }
        return o["calls"] * 10;
    "#;
    assert_eq!(run_int(long), 31);
}

#[test]
fn chain_evaluates_left_to_right_without_short_circuit() {
    let body = r#"
        var o = {"log" = ""};
        var at = func(o, name, value) { o["log"] = o["log"] .. name; return value; };
        var ok = at(o, "a", 3) < at(o, "b", 2) < at(o, "c", 1);
        if ok { return "wrong"; }
        return o["log"];
    "#;
    match run(body) {
        Ok(_) => {}
        Err(e) => panic!("chain failed: {:?}", e),
    }
    assert!(run_bool(
        &body.replace(r#"return o["log"];"#, r#"return o["log"] == "abc";"#)
    ));
}

#[test]
fn chain_reports_type_errors_of_any_pair() {
    assert_runtime_error("return 1 < 2 < 2.5;", "cannot apply '<' to int and f32");
}

#[test]
fn chain_inside_function_called_many_times() {
    let body = "
        var between = func(lo, x, hi) { return lo <= x < hi; };
        var total = 0;
        for (var i = 0; i < 20; i++) {
            if between(5, i, 15) { total++; }
        }
        return total;
    ";
    assert_eq!(run_int(body), 10);
}

#[test]
fn chain_at_script_top_level() {
    let source = r#"
        var o = {"calls" = 0};
        var mid = func(o) { o["calls"]++; return 2; };
        const ok = 1 < mid(o) <= 2 != false;
        if !ok | o["calls"] != 1 { return 0; }
        return 1;
    "#;
    let mut env = FireEnv::new();
    let unit = env
        .load_script_from_source(0, source)
        .expect("script should compile");
    let init = unit.init().expect("script init");
    match env.run(init, &unit) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(1)), "{:?}", cell),
        Err(e) => panic!("chain failed in a script: {:?}", e),
    }
}

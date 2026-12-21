//! Parsing rules and error messages: `try` takes only a call, `as`
//! declarations do not hide types, unary `-` binds before `as`, and runtime
//! errors say what happened and with which types.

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

fn run_program(source: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = env.load_program_from_source(source, 0)?;
    env.run(unit.init().expect("program init function"), &unit)?;
    env.run_global_function("main", &unit, vec![])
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

fn error_text(result: Result<FireCell, FireError>, what: &str) -> String {
    match result {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", what, value),
        Err(e) => format!("{:?}", e),
    }
}

fn assert_runtime_error(body: &str, needles: &[&str]) {
    let text = error_text(run(body), body);

    for needle in needles {
        assert!(text.contains(needle), "expected {:?} in {}", needle, text);
    }

    assert!(!text.contains("InvalidInstruction("), "{}", text);
}

/// A parse error whose message contains `needle` and that points at `column`
/// of line 1.
fn assert_parse_error(source: &str, needle: &str, column: usize) {
    let text = match script(source) {
        Ok(ast) => panic!("expected {:?} to fail, got {:?}", source, ast),
        Err(e) => format!("{:?}", e),
    };

    assert!(text.contains(needle), "expected {:?} in {}", needle, text);

    let position = format!("line: 1, column: Some({}) }}", column);
    assert!(
        text.contains(&position),
        "expected the error at column {} of {:?}: {}",
        column,
        source,
        text
    );
}

fn ast_text(source: &str) -> String {
    match script(source) {
        Ok(ast) => format!("{:?}", ast),
        Err(e) => panic!("expected {:?} to parse, got {:?}", source, e),
    }
}

const TRY_MESSAGE: &str = "'try' must be followed by a call";

// ---------------------------------------------------------------------------
// try
// ---------------------------------------------------------------------------

#[test]
fn try_rejects_anything_but_a_call_in_the_parser() {
    // column of the offending expression:  1234567890123
    assert_parse_error("var x = try 1 + 2;", TRY_MESSAGE, 13);
    assert_parse_error("var x = try y;", TRY_MESSAGE, 13);
    assert_parse_error("var x = try y.field;", TRY_MESSAGE, 13);
    assert_parse_error("var x = try v[0];", TRY_MESSAGE, 13);
    assert_parse_error("var x = try -f();", TRY_MESSAGE, 13);
    assert_parse_error("var x = try \"s\";", TRY_MESSAGE, 13);
    assert_parse_error("var x = try f;", TRY_MESSAGE, 13);
}

#[test]
fn try_reports_a_missing_call_at_the_end_of_the_source() {
    let text = match script("var x = try") {
        Ok(ast) => panic!("expected an error, got {:?}", ast),
        Err(e) => format!("{:?}", e),
    };

    assert!(text.contains(TRY_MESSAGE), "{}", text);
}

#[test]
fn try_accepts_function_method_and_operation_calls() {
    assert_eq!(
        run_int("var f = func() { return 7; }; return try f() else 0;"),
        7
    );
    assert_eq!(
        run_int("var v = [func() { return 3; }]; return try v[0]() else 0;"),
        3
    );
    assert_eq!(
        run_int(r#"var m = {"a" = 1, "b" = 2}; return try m.len() else 0;"#),
        2
    );
    assert_eq!(
        run_int("oper plus(a, b) { return a + b; } return try 1 plus 2 else 0;"),
        3
    );
    assert_eq!(
        run_int("oper div(a, b) { return a / b; } return try 1 div 0 else -1;"),
        -1
    );
}

#[test]
fn try_ends_at_the_call() {
    // `try f() == 1` is `(try f()) == 1`.
    assert!(run_bool(
        "var f = func() { return 1; }; return try f() == 1;"
    ));
    assert!(!run_bool(
        "var f = func() { return 1 / 0; }; return try f() == 1;"
    ));
    assert_eq!(
        run_int("var f = func() { return 1; }; return try f() else 0 + 10;"),
        11
    );

    let text = ast_text("var x = try f() == 1;");
    let binary = text.find("Binary").expect("a binary expression");
    let tried = text.find("Try").expect("a try expression");
    assert!(binary < tried, "'==' should contain the try: {}", text);
}

#[test]
fn try_else_takes_a_unary_expression() {
    // `try f() else 0 == 0` is `(try f() else 0) == 0`.
    assert!(run_bool(
        "var f = func() { return 1 / 0; }; return try f() else 0 == 0;"
    ));
    assert!(!run_bool(
        "var f = func() { return 5; }; return try f() else 0 == 0;"
    ));
    assert_eq!(
        run_int("var f = func() { return 1 / 0; }; return try f() else -1;"),
        -1
    );
    assert_eq!(
        run_int("var f = func() { return 1 / 0; }; return try f() else (1 + 2);"),
        3
    );
    assert_eq!(
        run_int(
            "var f = func() { return 1 / 0; }; var g = func() { return 9; }; return try f() else g();"
        ),
        9
    );
}

#[test]
fn try_operation_in_a_program() {
    let source = r#"
        func check(v, t) { return v as t; }
        oper is(v, t) { return try check(v, t) else false; }
        func main() { return (try 1 is int) == (1 is int); }
    "#;

    match run_program(source) {
        Ok(FireCell::Bool(true)) => {}
        other => panic!("expected true, got {:?}", other),
    }
}

// ---------------------------------------------------------------------------
// `x as Name;` does not hide a type
// ---------------------------------------------------------------------------

#[test]
fn as_declaration_cannot_hide_a_local_type() {
    let text = error_text(
        run("type Point { var x; } var p = Point:{x = 1}; p as Point; return 0;"),
        "p as Point;",
    );

    assert!(text.contains("would hide the type 'Point'"), "{}", text);
    assert!(text.contains("var y = x as Point;"), "{}", text);
}

#[test]
fn as_declaration_cannot_hide_a_type_from_an_outer_scope() {
    let text = error_text(
        run("type Point { var x; } var p = Point:{x = 1}; if true { p as const Point; } return 0;"),
        "p as const Point;",
    );

    assert!(text.contains("would hide the type 'Point'"), "{}", text);

    let text = error_text(
        run("type Point { var x; } var p = Point:{x = 1}; p as q, Point; return 0;"),
        "p as q, Point;",
    );

    assert!(text.contains("would hide the type 'Point'"), "{}", text);
}

#[test]
fn as_declaration_cannot_hide_a_global_type() {
    let source = r#"
        type Point { var x; }
        func main() { var p = Point:{x = 1}; p as Point; return 0; }
    "#;

    let text = error_text(run_program(source), "program p as Point;");
    assert!(text.contains("would hide the type 'Point'"), "{}", text);
}

#[test]
fn as_declaration_of_other_names_still_works() {
    assert_eq!(
        run_int("type Point { var x; } var p = Point:{x = 4}; p as Point as q; return q.x;"),
        4
    );
    assert_eq!(run_int("var a = 5; a as b; return b;"), 5);
}

#[test]
fn explicit_shadowing_of_a_type_still_works() {
    // `var` still shadows a type; once shadowed, the name is a variable.
    assert_eq!(
        run_int("type Point { var x; } var Point = 3; return Point;"),
        3
    );
    assert_eq!(
        run_int("type Point { var x; } var Point = 3; 8 as Point; return Point;"),
        8
    );
    // A type in an inner scope is gone after it.
    assert_eq!(
        run_int("if true { type Point { var x; } } 2 as Point; return Point;"),
        2
    );
}

// ---------------------------------------------------------------------------
// Unary `-` / `!` and `as`
// ---------------------------------------------------------------------------

#[test]
fn unary_minus_applies_before_as() {
    let text = ast_text("var x = -1 as uint;");
    let binary = text.find("Binary").expect("a binary expression");
    let unary = text.find("Unary").expect("a unary expression");
    assert!(binary < unary, "'as' should contain the negation: {}", text);

    let text = error_text(run("return -1 as uint;"), "-1 as uint");
    assert!(text.contains("InvalidConversion"), "{}", text);
    assert!(text.contains("Int(-1)"), "{}", text);

    match run("return -5 as f64;") {
        Ok(FireCell::Float64(value)) => assert_eq!(value, -5.0),
        other => panic!("expected -5.0, got {:?}", other),
    }

    assert_eq!(run_int("var x = 3; return -x as int;"), -3);
    assert!(run_bool("return !false as bool;"));
}

#[test]
fn unary_minus_still_applies_after_power() {
    // `-a ** 2` is `-(a ** 2)`.
    assert_eq!(run_int("var a = 3; return -a ** 2;"), -9);
    assert_eq!(run_int("return 2 * 3 as int;"), 6);
}

// ---------------------------------------------------------------------------
// Runtime error messages
// ---------------------------------------------------------------------------

#[test]
fn overflow_names_the_operation_and_the_type() {
    assert_runtime_error(
        "return 255b + 1b;",
        &["NumericOverflow", "255b + 1b", "byte", "0b to 255b"],
    );
    assert_runtime_error(
        "var a = 0u; return a - 1u;",
        &["NumericOverflow", "0u - 1u", "uint"],
    );
    assert_runtime_error("return 0u - 1u;", &["NumericOverflow", "0u - 1u", "uint"]);
    assert_runtime_error(
        "var m = 9223372036854775807; return m + 1;",
        &["NumericOverflow", "9223372036854775807 + 1", "int"],
    );
    assert_runtime_error(
        "return 16b * 16b;",
        &["NumericOverflow", "16b * 16b", "byte"],
    );
    assert_runtime_error(
        "var b = 2b; b **= 9b; return 0;",
        &["NumericOverflow", "2b ** 9b"],
    );
    assert_runtime_error(
        "var m = -9223372036854775807 - 1; return -m;",
        &["NumericOverflow", "int"],
    );
}

#[test]
fn division_by_zero_names_the_operation_and_the_type() {
    assert_runtime_error("return 1 / 0;", &["DivisionByZero", "1 / 0", "int"]);
    assert_runtime_error(
        "var z = 0u; return 7u / z;",
        &["DivisionByZero", "7u / 0u", "uint"],
    );
    assert_runtime_error(
        "var z = 0b; return 7b % z;",
        &["DivisionByZero", "remainder", "7b % 0b", "byte"],
    );
    assert_runtime_error(
        "return 1.5f64 / 0.0f64;",
        &["DivisionByZero", "1.5 / 0.0", "f64"],
    );
}

#[test]
fn not_on_a_number_says_bools_only() {
    assert_runtime_error(
        "return !1;",
        &["cannot apply unary '!' to int", "only negates bools"],
    );
    assert_runtime_error(
        "var s = \"a\"; return !s;",
        &["cannot apply unary '!' to string"],
    );
}

#[test]
fn negate_names_the_type() {
    assert_runtime_error(
        "var s = \"a\"; return -s;",
        &["cannot apply unary '-' to string"],
    );
    assert_runtime_error(
        "var u = 1u; return -u;",
        &["cannot apply unary '-' to uint", "no negative values"],
    );
}

#[test]
fn bitwise_symbols_say_the_operator_does_not_exist() {
    for (source, symbol) in [
        ("var x = 1 ^ 2;", "'^'"),
        ("var x = 1^2;", "'^'"),
        ("var x = ~1;", "'~'"),
    ] {
        let text = match script(source) {
            Ok(ast) => panic!("expected {:?} to fail, got {:?}", source, ast),
            Err(e) => format!("{:?}", e),
        };

        assert!(text.contains(symbol), "{}", text);
        assert!(text.contains("is not an operator in Fire"), "{}", text);
        assert!(text.contains("no bitwise operators"), "{}", text);
    }
}

#[test]
fn map_literal_at_the_start_of_a_statement_is_explained() {
    for source in [
        r#"{"a" = 1}.len();"#,
        r#"{"a" = 1}["a"];"#,
        r#"{"a" = 1};"#,
        r#"{"a" = 1} as map;"#,
    ] {
        assert_parse_error(source, "a statement cannot start with a map literal", 1);
    }

    assert_eq!(run_int(r#"({"a" = 1}).len(); return 1;"#), 1);
    assert_eq!(run_int(r#"return ({"a" = 1, "b" = 2}).len();"#), 2);
}

#[test]
fn blocks_at_the_start_of_a_statement_still_work() {
    assert_eq!(run_int("var x = 1; { x = 2; } return x;"), 2);
    assert_eq!(run_int("var x = 1; {} return x;"), 1);
    assert_eq!(run_int("var x = 1; { var y = 5; x = y; } return x;"), 5);
}

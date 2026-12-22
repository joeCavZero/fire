//! Const module members cannot be reassigned, var members can; what a member
//! holds can change either way, unless it is frozen. A type construction `T:{...}` only sets fields that `T`
//! declares, each once; its names are field names, while in a map literal
//! `{k = 1}` the key is the value of `k`.

mod common;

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

/// Runs a program's `main` and returns its result (or the first error).
fn run_program(source: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = env.load_program_from_source(source, 0)?;
    env.run(unit.init().unwrap(), &unit)?;
    env.run_global_function("main", &unit, vec![])
        .map(|cell| cell.value().clone())
}

const IMMUTABLE: &str = "CannotMutateImmutable";

// ---------------------------------------------------------------- const module members (script)

#[test]
fn const_member_cannot_be_reassigned() {
    assert_runtime_error("mod m { const x = 1; } m:x = 5; return 0;", IMMUTABLE);
    assert_runtime_error("mod m { const x = 1; } m:x += 5; return 0;", IMMUTABLE);
    assert_runtime_error("mod m { const x = 1; } m:x++; return 0;", IMMUTABLE);
    assert_runtime_error("mod m { const a, b = 1, 2; } m:b = 5; return 0;", IMMUTABLE);
    assert_runtime_error(
        "mod m { const x = 1; } var y = 0; y, m:x = 1, 2; return 0;",
        IMMUTABLE,
    );
}

#[test]
fn the_content_of_a_const_member_is_mutable() {
    for (member, write, read, kind) in [
        ("[1]", "m:x[0] = 5;", "m:x[0]", "vector"),
        (r#"{"a" = 1}"#, r#"m:x["a"] = 5;"#, r#"m:x["a"]"#, "map"),
        (
            r#"{"a" = 1}"#,
            r#"m:x.remove("a");"#,
            "m:x.len() + 5",
            "map",
        ),
        ("P:{x = 1}", "m:x.x = 5;", "m:x.x", "object"),
    ] {
        let point = "type P { var x: int; }";
        let body = format!(
            "{} mod m {{ const x = {}; }} {} return {};",
            point, member, write, read
        );
        assert_eq!(run_int(&body), 5, "{}", body);

        common::assert_frozen(
            &format!(
                "{} mod m {{ const x = freeze({}); }} {} return 0;",
                point, member, write
            ),
            kind,
        );
    }
}

#[test]
fn other_const_member_kinds() {
    assert_runtime_error(
        "mod m { const f = func() { return 1; }; } m:f = 2; return 0;",
        IMMUTABLE,
    );
    assert_runtime_error(
        "mod m { const mod inner { var y = 1; } } m:inner = 2; return 0;",
        IMMUTABLE,
    );
    // The members of a const inner module follow their own declaration.
    assert_eq!(
        run_int("mod m { const mod inner { var y = 1; } } m:inner:y = 2; return m:inner:y;"),
        2
    );
    assert_runtime_error(
        "mod m { mod inner { const y = 1; } } m:inner:y = 2; return 0;",
        IMMUTABLE,
    );
}

#[test]
fn const_members_can_be_read() {
    assert_eq!(
        run_int("mod m { const x = 4; const v = [1, 2]; } return m:x + m:v[1];"),
        6
    );
}

#[test]
fn var_members_stay_mutable() {
    assert_eq!(
        run_int(
            r#"mod m { var x = 1; var v = [1]; var d = {"a" = 1}; const k = 0; }
               m:x = 5; m:x++; m:v[0] = 2; m:d["a"] = 3;
               return m:x + m:v[0] + m:d["a"] + m:k;"#
        ),
        11
    );
    assert_eq!(
        run_int("mod m { mod inner { var y = 1; } } m:inner:y = 3; return m:inner:y;"),
        3
    );
}

#[test]
fn module_literals_follow_the_same_rules() {
    assert_runtime_error(
        "var m = mod { const x = 1; }; m:x = 5; return 0;",
        IMMUTABLE,
    );
    assert_eq!(
        run_int("var m = mod { const v = [1]; }; m:v[0] = 5; return m:v[0];"),
        5
    );
    common::assert_frozen(
        "var m = mod { const v = freeze([1]); }; m:v[0] = 5; return 0;",
        "vector",
    );
    assert_eq!(
        run_int("var m = mod { var x = 1; }; m:x = 5; return m:x;"),
        5
    );
    // A const module: the name is const, the members are what they declare.
    assert_eq!(
        run_int("const m = mod { var x = 1; }; m:x = 5; return m:x;"),
        5
    );
    assert_runtime_error(
        "const m = mod { const x = 1; }; m:x = 5; return 0;",
        IMMUTABLE,
    );
    assert_runtime_error(
        "const m = mod { var x = 1; }; m = 5; return 0;",
        "it is declared const",
    );
}

// ---------------------------------------------------------------- const module members (program)

#[test]
fn const_member_in_program_mode() {
    let error = run_program(
        "mod m { const x = 1; var y = 1; }
         func main() { m:x = 5; return m:x; }",
    );
    match error {
        Err(e) => assert!(format!("{}", e).contains(IMMUTABLE), "{:?}", e),
        Ok(value) => panic!("expected an error, got {:?}", value),
    }

    common::assert_program_int(
        "mod m { const v = [1]; }
         func main() { m:v[0] = 5; return m:v[0]; }",
        5,
    );
    common::assert_program_error(
        "mod m { const v = freeze([1]); }
         func main() { m:v[0] = 5; return 0; }",
        &common::frozen("vector"),
    );

    match run_program(
        "mod m { const x = 1; var y = 1; }
         func main() { m:y = 5; m:y++; return m:x + m:y; }",
    ) {
        Ok(FireCell::Int(value)) => assert_eq!(value, 7),
        other => panic!("expected 7, got {:?}", other),
    }
}

// ---------------------------------------------------------------- type construction

const POINT: &str = "type P { var x: int; var y: int; }";

#[test]
fn construction_sets_declared_fields() {
    assert_eq!(
        run_int(&format!(
            "{} var p = P:{{x = 1, y = 2}}; return p.x * 10 + p.y;",
            POINT
        )),
        12
    );
    // Fields not given keep the type's value.
    assert_eq!(
        run_int("type P { var x = 7; var y: int; } var p = P:{y = 1}; return p.x;"),
        7
    );
    assert_eq!(run_int(&format!("{} var p = P:{{}}; return 1;", POINT)), 1);
}

#[test]
fn unknown_field_is_an_error() {
    let message = "'z' is not a field of this type: a construction 'T:{...}' can only set the fields that T declares";
    assert_runtime_error(
        &format!("{} var p = P:{{z = 1}}; return 0;", POINT),
        message,
    );
    assert_runtime_error(
        &format!("{} var p = P:{{x = 1, z = 1}}; return 0;", POINT),
        message,
    );
    assert_runtime_error(
        "mod geo { type P { var x: int; } } var p = geo:P:{x = 1, z = 2}; return 0;",
        "UnknownField",
    );
    // Fields of super types are declared fields.
    assert_eq!(
        run_int(
            "type A { var a: int; } type B: A { var b: int; } var p = B:{a = 1, b = 2}; return p.a + p.b;"
        ),
        3
    );
}

#[test]
fn repeated_field_is_an_error() {
    let message = "the field 'x' is set twice in this construction: set each field once";
    assert_parse_error("var p = P:{x = 1, x = 2};", message);
    assert_parse_error("var p = P:{x = 1, y = 2, x = 3};", message);
    assert_parse_error("var p = geo:P:{x = 1, x = 2};", message);
}

#[test]
fn construction_names_are_fields_but_map_keys_are_values() {
    // In `P:{x = x}` the left `x` is the field, the right `x` the variable.
    assert_eq!(
        run_int(&format!(
            "{} var x = 9; var p = P:{{x = x, y = 0}}; return p.x;",
            POINT
        )),
        9
    );
    // In a map literal `{x = 1}` the key is the value of `x`.
    assert_eq!(
        run_int(r#"var x = "key"; var m = {x = 1}; return m["key"];"#),
        1
    );
    assert!(run(r#"var x = "key"; var m = {x = 1}; return m["x"];"#).is_err());
}

#[test]
fn construction_still_respects_const_fields() {
    assert_runtime_error(
        "type P { const k = 3; var x: int; } var p = P:{k = 1}; return 0;",
        IMMUTABLE,
    );
}

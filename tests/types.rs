//! Vectors and maps have opaque runtime types, like `func`: `vec` and `map`.
//! `x as vec` / `x as map` only check the kind and return the same value;
//! `x is vec` / `x is map` test it. Item types (`vec[T]`, `map[K -> V]`) and
//! unions (`A|B`) are only written in type hints, which have no runtime
//! effect. `T[]` and `map(K, V)` are not types.

mod common;

use fire::core::*;
use fire::lexer::*;
use fire::parser::*;

fn script(source: &str) -> Result<FireAST, FireError> {
    parse_script(lex_source(source.to_string(), 0)?)
}

fn statements(source: &str) -> Vec<FirePositionedStatement> {
    match script(source) {
        Ok(FireAST::Script(statements)) => statements,
        Ok(other) => panic!("expected script, got {:?}", other),
        Err(e) => panic!("expected {:?} to parse, got {:?}", source, e),
    }
}

fn assert_error(source: &str, needle: &str) {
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

fn render_type(type_expression: &FireTypeExpression) -> String {
    match type_expression {
        FireTypeExpression::Int => "int".to_string(),
        FireTypeExpression::String => "string".to_string(),
        FireTypeExpression::Float32 => "f32".to_string(),
        FireTypeExpression::Nil => "nil".to_string(),
        FireTypeExpression::Vector => "vec".to_string(),
        FireTypeExpression::Map => "map".to_string(),
        FireTypeExpression::Custom(expression) => render_expression(&expression.value),
        other => format!("{:?}", other),
    }
}

fn render_expression(expression: &FireExpression) -> String {
    match expression {
        FireExpression::Identifier(name) => name.value.clone(),
        FireExpression::MemberAccess(access) => format!(
            "{}:{}",
            render_expression(&access.object.value),
            access.name.value
        ),
        FireExpression::Type(type_expression) => render_type(&type_expression.value),
        other => format!("{:?}", other),
    }
}

/// Renders a hint back to source: `int|string`, `map[string -> vec[int]]`.
fn render_hint(hint: &FireTypeHint) -> String {
    match hint {
        FireTypeHint::Type(type_expression) => render_type(type_expression),
        FireTypeHint::Union(alternatives) => alternatives
            .iter()
            .map(|alternative| render_hint(&alternative.value))
            .collect::<Vec<_>>()
            .join("|"),
        FireTypeHint::Vector(item) => format!("vec[{}]", render_hint(&item.value)),
        FireTypeHint::Map(key, value) => format!(
            "map[{} -> {}]",
            render_hint(&key.value),
            render_hint(&value.value)
        ),
    }
}

fn variable_hints(source: &str) -> Vec<String> {
    match &statements(source)[0].value {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Var(declaration))) => {
            declaration
                .value
                .names
                .iter()
                .map(|name| render_hint(&name.type_hint.as_ref().expect("type hint").value))
                .collect()
        }
        other => panic!("expected var declaration, got {:?}", other),
    }
}

fn first_value(source: &str) -> FirePositionedExpression {
    match &statements(source)[0].value {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Var(declaration))) => {
            declaration.value.values[0].clone()
        }
        other => panic!("expected var declaration, got {:?}", other),
    }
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

// ---------------------------------------------------------------- type hints

#[test]
fn union_hints() {
    assert_eq!(
        variable_hints("var x: int|string, y: Point|geo:Point|nil = 1;"),
        vec!["int|string", "Point|geo:Point|nil"]
    );
}

#[test]
fn container_hints() {
    assert_eq!(
        variable_hints(
            "var a: vec, b: map, c: vec[int|string], d: map[int|string -> int|f32], e: map[string -> vec[int]];"
        ),
        vec![
            "vec",
            "map",
            "vec[int|string]",
            "map[int|string -> int|f32]",
            "map[string -> vec[int]]"
        ]
    );
    assert_eq!(
        variable_hints("var a: vec[vec[map[int -> geo:Point]]]|nil;"),
        vec!["vec[vec[map[int -> geo:Point]]]|nil"]
    );
}

#[test]
fn hints_in_params_returns_fields_and_loops() {
    match &statements(
        "func f(xs: vec[int], m: map[string -> int]|nil) -> map[string -> int] { return {}; }",
    )[0]
    .value
    {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Function(function))) => {
            let params: Vec<String> = function
                .value
                .params
                .iter()
                .map(|param| render_hint(&param.value.type_hint.as_ref().unwrap().value))
                .collect();
            assert_eq!(params, vec!["vec[int]", "map[string -> int]|nil"]);
            assert_eq!(
                render_hint(&function.value.return_type.as_ref().unwrap().value),
                "map[string -> int]"
            );
        }
        other => panic!("expected function, got {:?}", other),
    }

    statements("var f = func(a: int|string) -> vec[int|string] { return [a]; };");
    statements("oper o(a: vec[int], b: int) -> int|nil { return nil; }");
    statements("type T { var xs: vec[string]; var m: map[int -> T]|nil; }");
    statements("for each k: string|int, v: vec[int] in m { }");
}

#[test]
fn hints_have_no_runtime_effect() {
    assert_eq!(
        run_int(
            r#"var x: int|string = "not checked";
               var v: vec[int] = ["a"];
               var m: map[int -> int] = {"a" = "b"};
               var f = func() -> map[string -> int] { return {"a" = 1}; };
               return f()["a"];"#
        ),
        1
    );
}

#[test]
fn hint_syntax_errors() {
    assert_error("var v: vec[int = [];", "expected ']' to close 'vec[T]'");
    assert_error(
        "var m: map[int, int] = {};",
        "expected '->' between the key and value types of 'map[K -> V]'",
    );
    assert_error(
        "var m: map[int -> int = {};",
        "expected ']' to close 'map[K -> V]'",
    );
    assert_error(
        "var m: map(int, int) = {};",
        "'map(K, V)' is not used: a type hint writes 'map[K -> V]'",
    );
    assert_error("var x: int| = 1;", "expected type expression");
}

#[test]
fn old_vector_type_syntax_is_an_error() {
    let message = "'T[]' is not a type: a vector is 'vec' (a type hint can say 'vec[T]')";
    assert_error("var a: int[];", message);
    assert_error("var a: Point[];", message);
    assert_error("func f() -> int[][] { return []; }", message);
    assert_error("var a = x as int[];", message);
    assert_error("var a = x as Point[];", message);
    assert_error("var t = int[];", message);
    assert_error("var t = Point[];", message);
    assert_error("var t = geo:Point[][];", message);
    assert_error("var a: [int];", "'[T]' is not a type");
}

// ---------------------------------------------------------------- type values

#[test]
fn vec_and_map_are_plain_type_values() {
    for (source, expected) in [
        ("var a = x as vec;", "vec"),
        ("var a = x as map;", "map"),
        ("var a = x as geo:Point;", "geo:Point"),
    ] {
        match first_value(source).value {
            FireExpression::Binary {
                operator: FireBinaryOperator::As,
                right,
                ..
            } => assert_eq!(render_expression(&right.value), expected, "{}", source),
            other => panic!("expected conversion in {:?}, got {:?}", source, other),
        }
    }

    assert_eq!(render_expression(&first_value("var t = vec;").value), "vec");
    assert_eq!(render_expression(&first_value("var t = map;").value), "map");

    for source in ["var r = x is vec;", "var r = x impls map;"] {
        match first_value(source).value {
            FireExpression::OperationCall { right, .. } => {
                assert!(matches!(right.value, FireExpression::Type(_)), "{}", source)
            }
            other => panic!("expected operation call in {:?}, got {:?}", source, other),
        }
    }
}

#[test]
fn detailed_types_are_only_for_hints() {
    let vec_message = "'vec[T]' is only written in type hints; 'as' and is/impls use plain 'vec'";
    let map_message =
        "'map[K -> V]' is only written in type hints; 'as' and is/impls use plain 'map'";

    assert_error("var a = x as vec[int];", vec_message);
    assert_error("var r = x is vec[int];", vec_message);
    assert_error("var t = vec[int];", vec_message);
    assert_error("var a = x as map[string -> int];", map_message);
    assert_error("var r = x impls map[string -> int];", map_message);
    assert_error(
        "var a = x as map(string, int);",
        "'map(K, V)' is not a type: 'as' and is/impls use plain 'map'",
    );
    assert_error(
        "var t = map(string, int);",
        "'map(K, V)' is not a type: 'as' and is/impls use plain 'map'",
    );
    // In an expression '|' stays the bool operator: `(x as int) | string`.
    match first_value("var a = x as int|string;").value {
        FireExpression::Binary {
            operator: FireBinaryOperator::NonShortCircuitOr,
            ..
        } => {}
        other => panic!("expected '|' after the conversion, got {:?}", other),
    }
}

#[test]
fn vec_and_map_are_keywords() {
    assert!(script("var vec = 1;").is_err());
    assert!(script("var map = 1;").is_err());
}

#[test]
fn indexing_still_works() {
    match first_value("var x = v[0];").value {
        FireExpression::Index(_) => {}
        other => panic!("expected index, got {:?}", other),
    }
    match first_value("var x = [1, 2][1];").value {
        FireExpression::Index(_) => {}
        other => panic!("expected index, got {:?}", other),
    }
}

// ---------------------------------------------------------------- as vec / as map

#[test]
fn as_vec_returns_the_same_vector() {
    assert_eq!(
        run_int("var v = [1]; var w = v as vec; w[0] = 5; return v[0];"),
        5
    );
    // Items are never converted or checked.
    assert_eq!(
        run_int(r#"var v = [1, "a", {"k" = 1}, [2]] as vec; return v[3][0];"#),
        2
    );
    assert_eq!(run_int("var v = [] as vec; return 7;"), 7);
}

#[test]
fn as_map_returns_the_same_map() {
    assert_eq!(
        run_int(r#"var m = {"a" = 1}; var n = m as map; n["b"] = 2; return m.len();"#),
        2
    );
}

#[test]
fn wrong_kind_is_invalid_conversion() {
    assert_runtime_error("var v = {} as vec; return 0;", "InvalidConversion");
    assert_runtime_error("var v = 1 as vec; return 0;", "InvalidConversion");
    assert_runtime_error(r#"var v = "abc" as vec; return 0;"#, "InvalidConversion");
    assert_runtime_error("var m = [1] as map; return 0;", "InvalidConversion");
    assert_runtime_error(
        "type P { var x: int; } var m = P:{x = 1} as map; return 0;",
        "InvalidConversion",
    );
}

#[test]
fn as_returns_the_same_value() {
    assert_eq!(
        run_int("const v = [1]; var w = v as vec; w[0] = 2; return v[0];"),
        2
    );
    common::assert_frozen(
        "const v = freeze([1]); var w = v as vec; w[0] = 2; return 0;",
        "vector",
    );
}

#[test]
fn type_values_from_variables() {
    assert_eq!(run_int("var t = vec; var v = [4] as t; return v[0];"), 4);
    assert_runtime_error(
        "var t = map; var v = [4] as t; return 0;",
        "InvalidConversion",
    );
}

// ---------------------------------------------------------------- is

#[test]
fn is_tests_vec_and_map() {
    // `is` is an ordinary operation; here it is written in Fire on top of `as`.
    let source = r#"
        func check(v, t) { var converted = v as t; return true; }
        oper is(v, t) { return try check(v, t) else false; }

        func main() {
            var t = vec;
            var results = [
                [1, 2] is vec, {} is map, [] is t,
                {} is vec, [1] is map, "s" is vec, 1 is map
            ];
            var score = 0;
            for each i, r in results {
                if r == (i < 3) { score++; }
            }
            return score;
        }
    "#;

    let mut env = FireEnv::new();
    let unit = env
        .load_program_from_source(source, 0)
        .expect("program should compile");
    env.run(unit.init().unwrap(), &unit).expect("program init");

    match env.run_global_function("main", &unit, vec![]) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(7)), "{:?}", cell),
        Err(e) => panic!("program failed: {:?}", e),
    }
}

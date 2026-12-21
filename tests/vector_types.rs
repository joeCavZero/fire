//! Vector types are written `T[]`: `int[]`, `Point[]`, `geo:Point[]`, `int[][]`.
//! `[int]` is never a type: it is a vector holding the type `int`. Vector types
//! have no fixed size (`int[3]` is an error). For custom bases the compiler
//! emits `CreateVectorType`, which checks at runtime that the base is a type.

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
            let text = format!("{:?}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

/// Renders a type expression compactly: `int[]`, `Point[]`, `geo:Point[][]`.
fn render(type_expression: &FireTypeExpression) -> String {
    match type_expression {
        FireTypeExpression::Int => "int".to_string(),
        FireTypeExpression::Uint => "uint".to_string(),
        FireTypeExpression::String => "string".to_string(),
        FireTypeExpression::Type => "type".to_string(),
        FireTypeExpression::Vector(inner) => format!("{}[]", render(&inner.value)),
        FireTypeExpression::Custom(expression) => render_expression(&expression.value),
        other => format!("{:?}", other),
    }
}

fn render_expression(expression: &FireExpression) -> String {
    match expression {
        FireExpression::Identifier(name) => name.value.clone(),
        FireExpression::MemberAccess(access) => {
            format!(
                "{}:{}",
                render_expression(&access.object.value),
                access.name.value
            )
        }
        FireExpression::Type(type_expression) => render(&type_expression.value),
        other => format!("{:?}", other),
    }
}

fn variable_hints(source: &str) -> Vec<String> {
    match &statements(source)[0].value {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Var(declaration))) => {
            declaration
                .value
                .names
                .iter()
                .map(|name| render(&name.type_hint.as_ref().expect("type hint").value))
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

// ------------------------------------------------------------ type contexts

#[test]
fn vector_type_hints() {
    assert_eq!(
        variable_hints("var a: int[], b: Point[], c: geo:Point[], d: int[][], e: type[];"),
        vec!["int[]", "Point[]", "geo:Point[]", "int[][]", "type[]"]
    );
}

#[test]
fn vector_types_in_params_returns_and_fields() {
    match &statements("func f(xs: int[], ps: geo:Point[][]) -> Point[] { return []; }")[0].value {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Function(function))) => {
            let params: Vec<String> = function
                .value
                .params
                .iter()
                .map(|param| render(&param.value.type_hint.as_ref().unwrap().value))
                .collect();
            assert_eq!(params, vec!["int[]", "geo:Point[][]"]);
            assert_eq!(
                render(&function.value.return_type.as_ref().unwrap().value),
                "Point[]"
            );
        }
        other => panic!("expected function, got {:?}", other),
    }

    assert_eq!(
        statements("var f = func() -> int[][] { return []; };").len(),
        1
    );

    match &statements("type T { var xs: string[]; }")[0].value {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Type(declaration))) => {
            match &declaration.value.fields[0] {
                FireBinded::Mutable(field) => assert_eq!(
                    render(&field.value.type_hint.as_ref().unwrap().value),
                    "string[]"
                ),
                other => panic!("expected mutable field, got {:?}", other),
            }
        }
        other => panic!("expected type, got {:?}", other),
    }
}

#[test]
fn vector_types_as_conversion_targets() {
    for (source, expected) in [
        ("var a = x as int[];", "int[]"),
        ("var a = x as Point[];", "Point[]"),
        ("var a = x as geo:Point[];", "geo:Point[]"),
        ("var a = x as int[][];", "int[][]"),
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
}

// ------------------------------------------------------------ expressions

fn operation_right(source: &str) -> FireExpression {
    match first_value(source).value {
        FireExpression::OperationCall { right, .. } => right.value,
        other => panic!("expected operation call in {:?}, got {:?}", source, other),
    }
}

#[test]
fn vector_types_with_is_and_impls() {
    assert_eq!(
        render_expression(&operation_right("var r = x is int[];")),
        "int[]"
    );
    assert_eq!(
        render_expression(&operation_right("var r = x is Point[];")),
        "Point[]"
    );
    assert_eq!(
        render_expression(&operation_right("var r = x impls geo:Point[][];")),
        "geo:Point[][]"
    );
}

#[test]
fn bracketed_types_are_vectors_of_type_values() {
    match operation_right("var r = x impls [int, uint];") {
        FireExpression::Literal(FirePositioned {
            value: FireLiteral::Vector(items),
            ..
        }) => {
            let rendered: Vec<String> = items
                .iter()
                .map(|item| render_expression(&item.value))
                .collect();
            assert_eq!(rendered, vec!["int", "uint"]);
        }
        other => panic!("expected a vector literal, got {:?}", other),
    }

    match first_value("var v = [int];").value {
        FireExpression::Literal(FirePositioned {
            value: FireLiteral::Vector(items),
            ..
        }) => assert_eq!(items.len(), 1),
        other => panic!("expected a vector literal, got {:?}", other),
    }
}

#[test]
fn vector_type_values_need_no_type_prefix() {
    assert_eq!(
        render_expression(&first_value("var t = int[];").value),
        "int[]"
    );
    assert_eq!(
        render_expression(&first_value("var t = Point[][];").value),
        "Point[][]"
    );
    assert_eq!(
        render_expression(&first_value("var t = type int[];").value),
        "int[]"
    );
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

// ------------------------------------------------------------ errors

#[test]
fn bracketed_type_is_not_a_type() {
    let message =
        "'[T]' is not a type (it is a vector holding the type T): write the vector type as 'T[]'";
    assert_error("var a: [int];", message);
    assert_error("var a = x as [int];", message);
    assert_error("func f(xs: [Point]) { }", message);
    assert_error("func f() -> [int] { return []; }", message);
    assert_error("var t = type [int];", message);
    assert_error("type T { var xs: [int]; }", message);
}

#[test]
fn vector_types_have_no_fixed_size() {
    let message = "vector types have no fixed size: write 'T[]' (vectors grow freely)";
    assert_error("var a: int[3];", message);
    assert_error("var a: Point[2];", message);
    assert_error("var a: int[][4];", message);
    assert_error("var a = x as int[3];", message);
    assert_error("var t = int[3];", message);
    assert_error("var t = Point[][3];", message);
}

#[test]
fn other_bracket_errors() {
    assert_error(
        "var a = x as type [int];",
        "'type [T]' is no longer used: write the vector type as 'T[]'",
    );
    assert_error("var a: int[x];", "expected ']' after '[' in a vector type");
    assert_error("var a: int[;", "expected ']' after '[' in a vector type");
}

// ------------------------------------------------------------ runtime

#[test]
fn builtin_vector_types_run() {
    assert_eq!(run_int("var v = [1, 2] as int[]; return v[1];"), 2);
    // Nested vectors and vectors of objects hold heap references, which
    // `FireValue::convert` does not follow yet (pre-existing limitation), so
    // only an empty outer vector converts to `int[][]` for now.
    assert_eq!(run_int("var v = [] as int[][]; return 1;"), 1);
    assert!(run("var v = [{x = 1}] as int[]; return 0;").is_err());
}

#[test]
fn custom_vector_types_run() {
    assert_eq!(
        run_int("type Point { var x: int; } var t = Point[]; var u = Point[][]; return 1;"),
        1
    );
    assert_eq!(
        run_int("mod geo { type Point { var x: int; } } var t = geo:Point[]; return 1;"),
        1
    );
    assert_eq!(
        run_int("type Point { var x: int; } var v = [] as Point[]; return 1;"),
        1
    );
}

#[test]
fn custom_vector_type_base_must_be_a_type() {
    match run("var notAType = 5; var t = notAType[]; return 1;") {
        Ok(value) => panic!("expected an error, got {:?}", value),
        Err(e) => {
            let text = format!("{:?}", e);
            assert!(text.contains("ExpectedType"), "{}", text);
            assert!(
                text.contains("the base of a vector type 'T[]' must be a type"),
                "{}",
                text
            );
        }
    }
    assert!(run("var notAType = 5; var v = [] as notAType[]; return 1;").is_err());
}

#[test]
fn custom_vector_types_survive_the_binary_format() {
    let source = "type Point { var x: int; } var t = Point[][]; var v = [] as Point[]; return 7;";

    let mut env = FireEnv::new();
    let bytes = env
        .compile_script_to_binary(source, 0)
        .expect("script compiles to binary");

    let mut env = FireEnv::new();
    let unit = env.load_script_from_binary(&bytes).expect("binary loads");
    let init = unit.init().expect("script init");

    match env.run(init, &unit) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(7)), "{:?}", cell),
        Err(e) => panic!("binary script failed: {:?}", e),
    }
}

//! Variable lists, multiple assignment, `as` declarations and `as` conversions.
//!
//! Rules (see docs/assignment.md):
//! - `var a, b = x, y;` / `const a, b = x;`: missing values are nil, extra values are an error.
//! - every value is evaluated before any name/target is bound or assigned.
//! - `a, p.x, v[i], m:n = ...;` and `a, b op= x, y;` (one value per target).
//! - `expr as [const] a, b;` is `var|const a, b = expr;`.
//! - inside an expression `as` always converts to a type: `value as T`.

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

fn single(source: &str) -> FireStatement {
    let mut statements = statements(source);
    assert_eq!(statements.len(), 1, "{:?}", statements);
    statements.remove(0).value
}

fn assert_error(result: Result<FireAST, FireError>, needle: &str) {
    match result {
        Ok(ast) => panic!("expected an error mentioning {:?}, got {:?}", needle, ast),
        Err(e) => {
            let text = format!("{:?}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

fn variables(statement: FireStatement) -> (bool, FireVariablesDeclaration) {
    match statement {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Var(declaration))) => {
            (false, declaration.value)
        }
        FireStatement::Declaration(FireBinded::Immutable(FireDeclaration::Var(declaration))) => {
            (true, declaration.value)
        }
        other => panic!("expected variable declaration, got {:?}", other),
    }
}

fn names(declaration: &FireVariablesDeclaration) -> Vec<String> {
    declaration
        .names
        .iter()
        .map(|name| name.name.value.clone())
        .collect()
}

/// Runs `body` as the body of a function and returns its result.
fn run(body: &str) -> Result<FireCell, FireError> {
    let source = format!("return func() {{ {} }};", body);
    let mut env = FireEnv::new();
    env.run_function_from_source(&source, vec![], 0)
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

// ------------------------------------------------------------ declarations

#[test]
fn var_list_with_per_name_type_hints() {
    let (constant, declaration) = variables(single("var a: int, b: string = 1, \"oi\";"));
    assert!(!constant);
    assert_eq!(names(&declaration), vec!["a", "b"]);
    assert!(matches!(
        declaration.names[0].type_hint.as_ref().map(|t| &t.value),
        Some(FireTypeHint::Type(FireTypeExpression::Int))
    ));
    assert!(matches!(
        declaration.names[1].type_hint.as_ref().map(|t| &t.value),
        Some(FireTypeHint::Type(FireTypeExpression::String))
    ));
    assert_eq!(declaration.values.len(), 2);

    let (_, declaration) = variables(single("var a, b: geometry:Point;"));
    assert_eq!(names(&declaration), vec!["a", "b"]);
    assert!(declaration.names[0].type_hint.is_none());
    assert!(declaration.names[1].type_hint.is_some());
    assert!(declaration.values.is_empty());
}

#[test]
fn const_list_and_missing_values() {
    let (constant, declaration) = variables(single("const a, b = 1;"));
    assert!(constant);
    assert_eq!(names(&declaration), vec!["a", "b"]);
    assert_eq!(declaration.values.len(), 1);

    assert_error(script("const a, b;"), "expected '=' in const declaration");
}

#[test]
fn extra_values_are_an_error() {
    assert_error(
        script("var a, b = 1, 2, 3;"),
        "too many values: 2 names but 3 values",
    );
    assert_error(
        script("const a = 1, 2;"),
        "too many values: 1 name but 2 values",
    );
    assert_error(
        script("var a, b; a, b = 1, 2, 3;"),
        "too many values: 2 names but 3 values",
    );
}

#[test]
fn missing_values_are_nil() {
    assert!(run_bool("var a, b = 1; return b == nil;"));
    assert!(run_bool("var a, b; return a == nil && b == nil;"));
    assert!(run_bool("const a, b = 1; return b == nil;"));
    assert_eq!(run_int("var a, b = 1; return a;"), 1);
}

#[test]
fn const_list_is_immutable() {
    assert!(run("const a, b = 1, 2; b = 3; return b;").is_err());
    assert!(run("const a, b = 1; b = 3; return 0;").is_err());
}

#[test]
fn declaration_values_are_evaluated_before_names_are_bound() {
    // The values read the outer a and b, not the ones being declared.
    assert_eq!(
        run_int("var a, b = 1, 2; var a, b = b, a; return a * 10 + b;"),
        21
    );
    assert_eq!(run_int("var a = 5; { var a, b = 1, a; return b; }"), 5);
}

#[test]
fn type_fields_accept_lists() {
    let statement = single("type T { var a, b: int = 1; const c, d = 3, 4; }");
    match statement {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Type(declaration))) => {
            let fields = &declaration.value.fields;
            assert_eq!(fields.len(), 4);
            let field_names: Vec<String> = fields
                .iter()
                .map(|field| match field {
                    FireBinded::Mutable(field) | FireBinded::Immutable(field) => {
                        field.value.name.value.clone()
                    }
                })
                .collect();
            assert_eq!(field_names, vec!["a", "b", "c", "d"]);
            match &fields[1] {
                FireBinded::Mutable(field) => {
                    assert!(field.value.value.is_none());
                    assert!(field.value.type_hint.is_some());
                }
                other => panic!("expected mutable field, got {:?}", other),
            }
            assert!(matches!(&fields[3], FireBinded::Immutable(_)));
        }
        other => panic!("expected type declaration, got {:?}", other),
    }
}

#[test]
fn modules_accept_lists() {
    assert_eq!(
        run_int("var m = mod { var a, b = 1, 2; const c, d = 3; }; return m:a * 10 + m:b;"),
        12
    );
    assert!(run_bool("mod m { var a, b = 1; } return m:b == nil;"));
    // Values are evaluated before the members are set (`a` reads the outer `b`).
    assert_eq!(
        run_int("var b = 4; mod m { var a, b = b, 5; } return m:a * 10 + m:b;"),
        45
    );
}

#[test]
fn program_mode_globals_accept_lists() {
    let source = "
        var a, b = 1, 2;
        const c, d = 3;
        func import_value() { return 9; }
        import_value() as e, f;
        mod m { var x, y = 7, 8; var z, w = y, x; }
        func main() {
            if d != nil || f != nil { return -1; }
            return a * 10000 + b * 1000 + c * 100 + e * 10 + m:z - m:w + 1;
        }
    ";

    let mut env = FireEnv::new();
    let unit = match env.load_program_from_source(source, 0) {
        Ok(unit) => unit,
        Err(e) => panic!("program failed to load: {:?}", e),
    };
    let init = unit.init().expect("program init");
    match env.run(init, &unit) {
        Ok(_) => {}
        Err(e) => panic!("program init failed: {:?}", e),
    }
    match env.run_global_function("main", &unit, vec![]) {
        Ok(cell) => match cell.value() {
            FireCell::Int(value) => assert_eq!(*value, 12392),
            other => panic!("expected int, got {:?}", other),
        },
        Err(e) => panic!("main failed: {:?}", e),
    }
}

// ------------------------------------------------------------ assignment

#[test]
fn multiple_assignment_parses_into_one_statement() {
    match single("x, p.x, v[i], m:n = 1, 2, 3, 4;") {
        FireStatement::Assign(assignment) => {
            assert_eq!(assignment.operator, FireAssignOperator::Assign);
            assert_eq!(assignment.targets.len(), 4);
            assert_eq!(assignment.values.len(), 4);
        }
        other => panic!("expected assignment, got {:?}", other),
    }
}

#[test]
fn swap() {
    assert_eq!(
        run_int("var a, b = 1, 2; a, b = b, a; return a * 10 + b;"),
        21
    );
    assert_eq!(
        run_int("var v = [1, 2]; v[0], v[1] = v[1], v[0]; return v[0] * 10 + v[1];"),
        21
    );
    assert_eq!(
        run_int(
            "type P { var x: int; var y: int; } var o = P:{x = 1, y = 2};
             o.x, o.y = o.y, o.x; return o.x * 10 + o.y;"
        ),
        21
    );
}

#[test]
fn all_target_kinds() {
    assert_eq!(
        run_int(
            "type P { var x: int; } var x = 0; var o = P:{x = 0}; var v = [0, 0]; mod m { var n = 0; }
             x, o.x, v[1], m:n = 4, 5, 6, 7;
             return x * 1000 + o.x * 100 + v[1] * 10 + m:n;"
        ),
        4567
    );
}

#[test]
fn missing_assignment_values_are_nil() {
    assert!(run_bool(
        "var a, b = 1, 2; a, b = 3; return a == 3 && b == nil;"
    ));
}

#[test]
fn targets_are_assigned_left_to_right_after_all_values() {
    // i is assigned first, so v[i] uses the new i (like Python).
    assert_eq!(
        run_int("var i = 0; var v = [0, 0]; i, v[i] = 1, 9; return v[1] * 10 + v[0];"),
        90
    );
    // Values are computed before any target changes.
    assert_eq!(
        run_int("var a, b = 1, 2; a, b = a + b, a; return a * 10 + b;"),
        31
    );
}

#[test]
fn compound_multiple_assignment_for_every_operator() {
    assert_eq!(
        run_int("var a, b = 10, 20; a, b += 1, 2; return a * 100 + b;"),
        1122
    );
    assert_eq!(
        run_int("var a, b = 10, 20; a, b -= 1, 2; return a * 100 + b;"),
        918
    );
    assert_eq!(
        run_int("var a, b = 10, 20; a, b *= 2, 3; return a * 100 + b;"),
        2060
    );
    assert_eq!(
        run_int("var a, b = 10, 20; a, b /= 2, 4; return a * 100 + b;"),
        505
    );
    assert_eq!(
        run_int("var a, b = 2, 3; a, b **= 3, 2; return a * 100 + b;"),
        809
    );
    assert_eq!(
        run_int("var a, b = 10, 20; a, b %= 3, 7; return a * 100 + b;"),
        106
    );
    // Every value is computed before the first target changes.
    assert_eq!(
        run_int("var a, b = 1, 2; a, b += b, a; return a * 10 + b;"),
        33
    );
    assert_eq!(
        run_int(
            "type P { var x: int; } var o = P:{x = 1}; var v = [1];
             o.x, v[0] += 2, 3; return o.x * 10 + v[0];"
        ),
        34
    );
}

#[test]
fn compound_assignment_needs_one_value_per_target() {
    assert_error(
        script("var a, b; a, b += 1;"),
        "compound assignment needs one value per target: 2 targets but 1 value",
    );
    assert_error(
        script("var a; a -= 1, 2;"),
        "compound assignment needs one value per target: 1 target but 2 values",
    );
}

#[test]
fn assignment_errors() {
    assert_error(
        script("var a, b; a, b;"),
        "expected '=' or a compound assignment after a list of targets, found ';'",
    );
    assert_error(script("var a; a, f() = 1, 2;"), "invalid assignment target");
    assert!(run("const c = 1; var a = 0; a, c = 1, 2; return a;").is_err());
}

#[test]
fn multiple_assignment_in_a_loop_with_constant_values() {
    assert_eq!(
        run_int(
            "const c = 5; var a, b, i = 0, 0, 0;
             while i < 3 { a, b = c, i; i += 1; }
             return a * 10 + b;"
        ),
        52
    );
}

#[test]
fn functions_return_a_single_value() {
    assert_error(
        script("func f() { return 1, 2; }"),
        "a function returns a single value",
    );
}

// ------------------------------------------------------------ `as` declarations

#[test]
fn as_declaration_is_variable_sugar() {
    let (constant, declaration) = variables(single("import(\"io\") as io;"));
    assert!(!constant);
    assert_eq!(names(&declaration), vec!["io"]);
    assert_eq!(declaration.values.len(), 1);

    let (constant, declaration) = variables(single("import(\"io\") as const io;"));
    assert!(constant);
    assert_eq!(names(&declaration), vec!["io"]);

    let (constant, declaration) = variables(single("foo() as a: int, b;"));
    assert!(!constant);
    assert_eq!(names(&declaration), vec!["a", "b"]);
    assert!(declaration.names[0].type_hint.is_some());
    assert_eq!(declaration.values.len(), 1);
}

#[test]
fn as_declaration_runs() {
    assert!(run_bool(
        "var f = func() { return 7; }; f() as a, b; return a == 7 && b == nil;"
    ));
    assert_eq!(
        run_int("var f = func() { return 7; }; f() as a; a = 8; return a;"),
        8
    );
    assert!(run("var f = func() { return 7; }; f() as const a; a = 8; return a;").is_err());
    // The value is computed before the names exist (shadowing).
    assert_eq!(run_int("var a = 3; a + 1 as a; return a;"), 4);
}

#[test]
fn as_declaration_errors() {
    assert_error(
        script("x, y as a;"),
        "an 'as' declaration takes a single value",
    );
    assert_error(
        script("x as a"),
        "missing ';' after 'as' declaration: expected ';', found end of input",
    );
    assert_error(
        script("loop { x as a }"),
        "missing ';' after 'as' declaration: expected ';', found '}'",
    );
}

// ------------------------------------------------------------ `as` conversion

fn conversion_target(expression: &FirePositionedExpression) -> &FireTypeExpression {
    match &expression.value {
        FireExpression::Binary {
            operator: FireBinaryOperator::As,
            right,
            ..
        } => match &right.value {
            FireExpression::Type(target) => &target.value,
            other => panic!("expected a type target, got {:?}", other),
        },
        other => panic!("expected a conversion, got {:?}", other),
    }
}

#[test]
fn as_inside_an_expression_always_converts() {
    let (_, declaration) = variables(single("var q = p as Point;"));
    assert!(matches!(
        conversion_target(&declaration.values[0]),
        FireTypeExpression::Custom(_)
    ));

    let (_, declaration) = variables(single("var q = p as geometry:Point;"));
    assert!(matches!(
        conversion_target(&declaration.values[0]),
        FireTypeExpression::Custom(_)
    ));

    let (_, declaration) = variables(single("var s = 1 as string;"));
    assert!(matches!(
        conversion_target(&declaration.values[0]),
        FireTypeExpression::String
    ));

    let (_, declaration) = variables(single("var s = v as vec;"));
    assert!(matches!(
        conversion_target(&declaration.values[0]),
        FireTypeExpression::Vector
    ));

    // An `as` that does not end the statement with names is a conversion,
    // even at statement level.
    match single("p as Point == q;") {
        FireStatement::Expression(_) => {}
        other => panic!("expected an expression statement, got {:?}", other),
    }
    match single("(p as Point).draw();") {
        FireStatement::Expression(_) => {}
        other => panic!("expected an expression statement, got {:?}", other),
    }
    match single("f(p as Point);") {
        FireStatement::Expression(_) => {}
        other => panic!("expected an expression statement, got {:?}", other),
    }
    // A conversion whose result is then declared.
    let (_, declaration) = variables(single("p as Point as q;"));
    assert_eq!(names(&declaration), vec!["q"]);
    conversion_target(&declaration.values[0]);
}

#[test]
fn conversion_target_has_a_single_form() {
    assert_error(
        script("var s = 1 as type string;"),
        "a conversion target is written without 'type': use 'value as T', not 'value as type T'",
    );
    assert_error(script("var s = 1 as type Point;"), "not 'value as type T'");
    // `type` alone is the type of types.
    let (_, declaration) = variables(single("var t = x as type;"));
    assert!(matches!(
        conversion_target(&declaration.values[0]),
        FireTypeExpression::Type
    ));
    // Only type expressions: no calls or arbitrary values.
    assert_error(
        script("var s = 1 as get_type();"),
        "function call is not allowed in type expressions",
    );
    assert_error(script("var s = 1 as 2;"), "expected a type after 'as'");
}

#[test]
fn conversion_runs() {
    match run("return 5 as f64;") {
        Ok(FireCell::Float64(value)) => assert_eq!(value, 5.0),
        other => panic!("expected f64, got {:?}", other),
    }
    assert_eq!(
        run_int(
            "type Point { var x: int; var y: int; } var p = Point:{x = 1, y = 2} as Point; return p.x;"
        ),
        1
    );
    assert_eq!(run_int("var x = 1 as int + 1; return x;"), 2);
}

#[test]
fn constant_propagation_respects_evaluation_order() {
    // `a` in the values is the outer constant, not the one being declared.
    assert_eq!(
        run_int("const a = 5; { const a, b = 1, a; return a * 10 + b; }"),
        15
    );
    assert_eq!(run_int("const a, b = 2, 3; return a * b;"), 6);
}

#[test]
fn lists_in_for_header() {
    assert_eq!(
        run_int(
            "var steps = 0;
             for (var i, j = 0, 10; i < j; i, j = i + 1, j - 1) { steps += 1; }
             return steps;"
        ),
        5
    );
}

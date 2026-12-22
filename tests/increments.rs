//! `x++;` / `x--;`: postfix-only statements, sugar for `x += 1;` / `x -= 1;`.
//! `++` and `--` are single tokens, so `--x`, `a--b`, `x+++y` and
//! `var y = i++;` are syntax errors. Double negation is written `-(-x)`.

use std::collections::HashMap;
use std::rc::Rc;

mod common;

use fire::core::*;
use fire::lexer::*;
use fire::parser::*;

fn tokens(source: &str) -> Vec<FireToken> {
    lex_source(source.to_string(), 0)
        .expect("source should lex")
        .into_iter()
        .map(|token| token.value)
        .collect()
}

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

fn run_using(body: &str, unit: &FireUnit, env: &mut FireEnv) -> Result<FireCell, FireError> {
    let source = format!("return func() {{ {} }};", body);
    env.run_function_from_source_using(&source, unit, vec![], 0)
        .map(|cell| cell.value().clone())
}

fn run(body: &str) -> Result<FireCell, FireError> {
    run_using(body, &FireUnit::library(), &mut FireEnv::new())
}

fn run_int(body: &str) -> isize {
    match run(body) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", body, other),
    }
}

// ------------------------------------------------------------ lexer

#[test]
fn increment_operators_are_single_tokens() {
    assert!(matches!(
        tokens("i++").as_slice(),
        [FireToken::Identifier(_), FireToken::DoublePlus]
    ));
    assert!(matches!(
        tokens("--x").as_slice(),
        [FireToken::DoubleMinus, FireToken::Identifier(_)]
    ));
    assert!(matches!(
        tokens("x+++y").as_slice(),
        [
            FireToken::Identifier(_),
            FireToken::DoublePlus,
            FireToken::Plus,
            FireToken::Identifier(_)
        ]
    ));
    // Separated signs stay separate tokens.
    assert!(matches!(
        tokens("- -x").as_slice(),
        [FireToken::Minus, FireToken::Minus, FireToken::Identifier(_)]
    ));
    // Longer operators still win.
    assert!(matches!(
        tokens("i += 1").as_slice(),
        [
            FireToken::Identifier(_),
            FireToken::PlusEquals,
            FireToken::IntLiteral(1)
        ]
    ));
}

// ------------------------------------------------------------ parsing

#[test]
fn increment_is_compound_assignment_sugar() {
    let statements = statements("i++; i--;");
    assert_eq!(statements.len(), 2);

    for (statement, operator) in statements
        .iter()
        .zip([FireAssignOperator::Add, FireAssignOperator::Subtract])
    {
        match &statement.value {
            FireStatement::Assign(assignment) => {
                assert_eq!(assignment.operator, operator);
                assert_eq!(assignment.targets.len(), 1);
                assert!(matches!(
                    &assignment.values[..],
                    [FirePositioned {
                        value: FireExpression::Literal(FirePositioned {
                            value: FireLiteral::Int(1),
                            ..
                        }),
                        ..
                    }]
                ));
            }
            other => panic!("expected assignment, got {:?}", other),
        }
    }
}

#[test]
fn increment_accepts_every_assignment_target() {
    assert_eq!(
        statements("x++; o.x--; v[i]++; m:n--; a.b[0].c++;").len(),
        5
    );
}

#[test]
fn increment_in_for_step() {
    assert_eq!(statements("for (var i = 0; i < 3; i++) { }").len(), 1);
    assert_eq!(statements("for (var i = 3; i > 0; i--) { }").len(), 1);
}

#[test]
fn prefix_increment_is_an_error() {
    assert_error(
        "--x;",
        "'--' is not a prefix operator: write the statement 'x--;', or '-(-x)' for a double negation",
    );
    assert_error(
        "++x;",
        "'++' is not a prefix operator: write the statement 'x++;'",
    );
    assert_error("var y = --x;", "'--' is not a prefix operator");
    assert_error("var y = 1 + ++x;", "'++' is not a prefix operator");
}

#[test]
fn increment_inside_an_expression_is_an_error() {
    assert_error(
        "var y = i++;",
        "'++' can only be used as a statement ('x++;'), not inside an expression",
    );
    assert_error(
        "var y = i--;",
        "'--' can only be used as a statement ('x--;'), not inside an expression",
    );
    assert_error("f(i++);", "'++' can only be used as a statement");
    assert_error("return i++;", "'++' can only be used as a statement");
    assert_error("v[i++] = 1;", "'++' can only be used as a statement");
    assert_error("var y = a--b;", "'--' can only be used as a statement");
    assert_error("if i++ { }", "'++' can only be used as a statement");
}

#[test]
fn increment_used_as_an_operator_is_an_error() {
    assert_error(
        "a--b;",
        "unexpected identifier 'b' after 'x--': '--' only forms the statement 'x--;'; to subtract a negative value write 'a - (-b)'",
    );
    assert_error(
        "x+++y;",
        "unexpected '+' after 'x++': '++' only forms the statement 'x++;'",
    );
    assert_error("x++ + 1;", "unexpected '+' after 'x++'");
    assert_error("x++ ++;", "unexpected '++' after 'x++'");
}

#[test]
fn increment_target_errors() {
    assert_error("f()++;", "invalid target for '++'");
    assert_error("1--;", "invalid target for '--'");
    assert_error("a + b++;", "invalid target for '++'");
    assert_error("a, b++;", "'++' and '--' take a single target");
    assert_error(
        "i++",
        "missing ';' after assignment: expected ';', found end of input",
    );
    assert_error(
        "loop { i++ }",
        "missing ';' after assignment: expected ';', found '}'",
    );
}

// ------------------------------------------------------------ runtime

#[test]
fn increment_and_decrement_run() {
    assert_eq!(run_int("var i = 1; i++; i++; i--; return i;"), 2);
    assert_eq!(
        run_int(
            "type T { var x: int; } var o = T:{x = 1}; var v = [10]; mod m { var n = 5; }
             o.x++; v[0]--; m:n++;
             return o.x * 100 + v[0] + m:n * 1000;"
        ),
        6209
    );
    assert_eq!(
        run_int("var n = 0; for (var i = 0; i < 4; i++) { n++; } return n;"),
        4
    );
    assert_eq!(
        run_int("var n = 0; for (var i = 4; i > 0; i--) { n += i; } return n;"),
        10
    );
}

#[test]
fn increment_respects_const() {
    assert!(run("const c = 1; c++; return c;").is_err());
    assert!(run("const c = 1; c--; return c;").is_err());
    assert!(run("type T { const x: int = 1; } var o = T:{}; o.x++; return o.x;").is_err());
    // Const protects the name, not what the value contains.
    assert_eq!(
        run_int("type T { var x: int; } const o = T:{x = 1}; o.x++; return o.x;"),
        2
    );
    assert_eq!(
        run_int(r#"const m = {"x" = 1}; m["x"]++; return m["x"];"#),
        2
    );
    common::assert_frozen(
        "type T { var x: int; } var o = freeze(T:{x = 1}); o.x++; return 0;",
        "object",
    );
    common::assert_frozen(r#"var m = freeze({"x" = 1}); m["x"]++; return 0;"#, "map");
}

#[test]
fn double_negation_is_written_with_parentheses() {
    assert_eq!(run_int("var x = 5; return -(-x);"), 5);
    assert_eq!(run_int("return 3 - (-1);"), 4);
    assert_error("return 3--1;", "'--' can only be used as a statement");
}

#[test]
fn increment_uses_custom_add_and_subtract() {
    let mut env = FireEnv::new();

    // `__add` / `__sub` receive (map, 1) and return a new map.
    let (add, _) = env
        .load_function_from_source(
            r#"return func(a, b) { return {"n" = a["n"] + b * 10}; };"#,
            0,
        )
        .expect("add function");
    let (subtract, _) = env
        .load_function_from_source(
            r#"return func(a, b) { return {"n" = a["n"] - b * 100}; };"#,
            0,
        )
        .expect("subtract function");

    let resolve = |function: FireHeapPtr| FireNativeFunction {
        call: Rc::new(move |_context: &mut FireNativeFunctionCallContext| {
            Ok(FireBinded::Mutable(FireCell::Reference(function)))
        }),
    };

    let unit = FireUnit::new(
        add,
        HashMap::new(),
        HashMap::new(),
        None,
        Some(resolve(add)),
        Some(resolve(subtract)),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    );

    match run_using(
        r#"var o = {"n" = 1000}; o++; o++; o--; return o["n"];"#,
        &unit,
        &mut env,
    ) {
        Ok(FireCell::Int(value)) => assert_eq!(value, 920),
        other => panic!("expected 920, got {:?}", other),
    }
}

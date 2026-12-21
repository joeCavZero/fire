//! Statement terminators: every statement ends with ';', except block
//! statements (func, if, while, for, loop, match, mod, type, oper, `{}`).

use fire::core::*;
use fire::lexer::*;
use fire::parser::*;

fn script(source: &str) -> Result<FireAST, FireError> {
    parse_script(lex_source(source.to_string(), 0)?)
}

fn program(source: &str) -> Result<FireAST, FireError> {
    parse_program(lex_source(source.to_string(), 0)?)
}

fn script_statements(source: &str) -> Vec<FirePositionedStatement> {
    match script(source) {
        Ok(FireAST::Script(statements)) => statements,
        Ok(other) => panic!("expected script, got {:?}", other),
        Err(e) => panic!("expected {:?} to parse, got {:?}", source, e),
    }
}

fn assert_parses(source: &str) {
    script_statements(source);
}

/// Asserts that parsing fails and that the error mentions `needle`.
fn assert_error(result: Result<FireAST, FireError>, needle: &str) -> String {
    match result {
        Ok(ast) => panic!("expected an error mentioning {:?}, got {:?}", needle, ast),
        Err(e) => {
            let text = format!("{:?}", e);
            assert!(
                text.contains(needle),
                "expected error to mention {:?}, got {}",
                needle,
                text
            );
            text
        }
    }
}

fn run_function(source: &str, args: Vec<FireBindedCell>) -> FireCell {
    let mut env = FireEnv::new();
    match env.run_function_from_source(source, args, 0) {
        Ok(cell) => cell.value().clone(),
        Err(e) => panic!("expected {:?} to run, got {:?}", source, e),
    }
}

// ---------------------------------------------------------------- accepted

#[test]
fn simple_statements_require_and_accept_semicolon() {
    let statements = script_statements(
        "var a = 1;
         const b = 2;
         a = a + b;
         a += 1;
         print(a);
         import(\"io\") as io;
         import(\"io\") as const io2: any;",
    );
    assert_eq!(statements.len(), 7);
}

#[test]
fn block_statements_take_no_semicolon() {
    let statements = script_statements(
        "func f(a) { return a; }
         const func g() { return; }
         type T { var x: int; func get() { return 1; } }
         mod m { var x = 1; func f() { return x; } }
         oper add(a, b) { return a + b; }
         if true { f(1); } else { f(2); }
         while false { break; }
         for (var i = 0; i < 3; i += 1) { continue; }
         loop { break; }
         match 1 { 1 { f(1); } else { f(2); } }
         { var inner = 1; }",
    );
    assert_eq!(statements.len(), 11);
}

#[test]
fn expressions_ending_in_brace_take_semicolon() {
    let statements = script_statements(
        r#"var f = func() { return 1; };
         var o = {"x" = 1};
         const m = mod { var y = 2; };
         var t = type { var z: int; };
         var op = oper(a, b) { return a; };
         (func() { return 1; })();"#,
    );
    assert_eq!(statements.len(), 6);
}

#[test]
fn empty_statements_are_ignored() {
    let statements = script_statements(";; var a = 1;; ; func f() { ;; return a;; };\n;");
    assert_eq!(statements.len(), 2);

    let statements = script_statements("if true { ; } ;");
    assert_eq!(statements.len(), 1);
    match &statements[0].value {
        FireStatement::If(statement) => assert!(statement.then_branch.is_empty()),
        other => panic!("expected if, got {:?}", other),
    }

    assert_parses("");
    assert_parses(";;;");
    assert_parses("type T { ; var x: int;; ; func f() { return 1; }; }");
    assert_parses("mod m { ; var x = 1;; };");
}

#[test]
fn statements_may_share_a_line_or_span_lines() {
    assert_parses("var a = 1; var b = 2; a = b;");
    // Without the old same-line rules, a statement continues until ';'.
    let statements = script_statements("var a = 1\n + 2\n * 3;");
    assert_eq!(statements.len(), 1);
    let statements = script_statements("var t = int\n;");
    assert_eq!(statements.len(), 1);
}

#[test]
fn infix_operations_span_lines() {
    // `is` used as an infix operation, operands on different lines.
    let statements = script_statements("var r = 1\n is\n int;");
    assert_eq!(statements.len(), 1);
    match &statements[0].value {
        FireStatement::Declaration(FireBinded::Mutable(FireDeclaration::Var(declaration))) => {
            match declaration.value.values.first() {
                Some(FirePositioned {
                    value: FireExpression::OperationCall { .. },
                    ..
                }) => {}
                other => panic!("expected operation call, got {:?}", other),
            }
        }
        other => panic!("expected var declaration, got {:?}", other),
    }
}

#[test]
fn for_header_semicolons() {
    assert_parses("for (;;) { break; }");
    assert_parses("for (var i = 0; i < 3; i += 1) { }");
    assert_parses("var i = 0; for (i = 0; i < 3;) { i += 1; }");
}

#[test]
fn program_mode_requires_semicolons_after_variables() {
    match program("var x = 1;\nconst y = 2;\nfunc main() { return x + y; }\nmod m { var z = 3; }") {
        Ok(FireAST::Program(declarations)) => assert_eq!(declarations.len(), 4),
        other => panic!("expected program, got {:?}", other),
    }

    assert_error(
        program("var x = 1\nfunc main() { }"),
        "missing ';' after variable declaration",
    );
}

// ---------------------------------------------------------------- rejected

#[test]
fn missing_semicolon_before_closing_brace_is_an_error() {
    let text = assert_error(
        script("func f() {\n    return 1\n}"),
        "missing ';' after return statement: expected ';', found '}'",
    );
    // Points at the line of the unterminated statement, not at the '}'.
    assert!(text.contains("line: 2"), "{}", text);
}

#[test]
fn missing_semicolon_messages_name_the_statement() {
    assert_error(
        script("var a = 1"),
        "missing ';' after variable declaration: expected ';', found end of input",
    );
    assert_error(
        script("const a = 1 var b = 2;"),
        "missing ';' after variable declaration: expected ';', found 'var'",
    );
    assert_error(script("var a = 1; a = 2"), "missing ';' after assignment");
    assert_error(
        script("var a = 1; a += 2 }"),
        "missing ';' after assignment: expected ';', found '}'",
    );
    assert_error(
        script("print(1)\nreturn;"),
        "missing ';' after expression statement: expected ';', found 'return'",
    );
    assert_error(
        script("print(1) 2;"),
        "missing ';' after expression statement: expected ';', found number '2'",
    );
    assert_error(
        script("print(1)\nprint;"),
        "identifier 'print' after an expression is read as an infix operation",
    );
    assert_error(
        script("import(\"io\") as io"),
        "missing ';' after 'as' declaration",
    );
    assert_error(script("loop { break }"), "missing ';' after 'break'");
    assert_error(script("loop { continue }"), "missing ';' after 'continue'");
    assert_error(
        script("func f() { return }"),
        "missing ';' after return statement: expected ';', found '}'",
    );
}

#[test]
fn expressions_ending_in_brace_still_need_semicolon() {
    assert_error(
        script("var f = func() { return 1; }\nf();"),
        "identifier 'f' after an expression is read as an infix operation; if it starts a new statement, add ';' before it",
    );
    assert_error(
        script("var o = {\"x\" = 1}\nvar p = 2;"),
        "missing ';' after variable declaration: expected ';', found 'var'",
    );
    assert_error(
        script("var m = mod { var x = 1; }"),
        "missing ';' after variable declaration",
    );
}

#[test]
fn type_and_module_bodies_require_semicolons() {
    assert_error(
        script("type T { var x: int }"),
        "missing ';' after variable declaration: expected ';', found '}'",
    );
    assert_error(
        script("type T { const x = 1 func f() { return 1; } }"),
        "missing ';' after variable declaration",
    );
    assert_error(
        script("mod m { var x = 1 }"),
        "missing ';' after variable declaration",
    );
}

#[test]
fn for_header_errors() {
    assert_error(
        script("for (var i = 0 i < 3; i += 1) { }"),
        "identifier 'i' after an expression is read as an infix operation",
    );
    assert_error(
        script("for (var i = 0 ; i < 3 ; i += 1 { }"),
        "expected ')'",
    );
    assert_error(
        script("for (i = 0 3; i < 3; i += 1) { }"),
        "missing ';' after for initializer: expected ';', found number '3'",
    );
    assert_error(
        script("for (var i = 0; i < 3 3) { }"),
        "missing ';' after for condition: expected ';', found number '3'",
    );
}

#[test]
fn identifier_after_expression_is_an_infix_operation_even_across_lines() {
    // Previously a line break ended the expression; now ';' is the only
    // terminator, so a missing ';' before an identifier yields `left op right`.
    let statements = script_statements("print(1)\nprint(2);");
    assert_eq!(statements.len(), 1);
    match &statements[0].value {
        FireStatement::Expression(FirePositioned {
            value: FireExpression::OperationCall { .. },
            ..
        }) => {}
        other => panic!("expected operation call, got {:?}", other),
    }
}

// ---------------------------------------------------------------- end to end

#[test]
fn runs_code_with_mandatory_semicolons() {
    let source = r#"
        var add = func(a, b) {
            var o = {"sum" = a + b};;
            if o["sum"] > 10 { return 10; }
            return o["sum"];
        };
        return add;
    "#;

    match run_function(
        source,
        vec![
            FireBinded::Mutable(FireCell::Int(2)),
            FireBinded::Mutable(FireCell::Int(3)),
        ],
    ) {
        FireCell::Int(5) => {}
        other => panic!("expected 5, got {:?}", other),
    }
}

//! Compile errors as the host receives them: one diagnostic per syntax error,
//! with a short message, an optional detail, the source id, line, column and
//! span, and no internal parser frames.

use fire::core::*;
use fire::lexer::*;
use fire::parser::*;

const SOURCE_ID: usize = 7;

fn load_script(source: &str) -> FireError {
    match FireEnv::new().load_script_from_source(SOURCE_ID, source) {
        Ok(_) => panic!("expected {:?} to fail", source),
        Err(e) => e,
    }
}

fn load_program(source: &str) -> FireError {
    match FireEnv::new().load_program_from_source(source, SOURCE_ID) {
        Ok(_) => panic!("expected {:?} to fail", source),
        Err(e) => e,
    }
}

/// The single diagnostic of `error`, checking that nothing internal leaked.
fn single(error: &FireError) -> &FireDiagnostic {
    let debug = format!("{:?}", error);
    assert!(!debug.contains("failed while"), "{}", debug);
    assert!(!debug.contains("Stack("), "{}", debug);

    match error {
        FireError::Diagnostic(diagnostic) => {
            assert_eq!(error.diagnostics().len(), 1);
            diagnostic
        }
        other => panic!("expected a single diagnostic, got {:?}", other),
    }
}

fn span(line: usize, start_column: usize, end_column: usize) -> Option<FireSpan> {
    Some(FireSpan {
        source_id: SOURCE_ID,
        line,
        start_column,
        end_column,
    })
}

// ---------------------------------------------------------------- syntax

#[test]
fn missing_semicolon_is_one_short_diagnostic() {
    let error = load_script("func f() {\n    print(1)\n}");
    let diagnostic = single(&error);

    assert_eq!(diagnostic.kind, FireDiagnosticKind::Syntax);
    assert_eq!(diagnostic.message, "missing ';' after expression statement");
    assert_eq!(
        diagnostic.detail.as_deref(),
        Some("expected ';', found '}'")
    );
    assert_eq!(diagnostic.source_id(), Some(SOURCE_ID));
    assert_eq!(diagnostic.line(), Some(2));
    assert_eq!(diagnostic.column(), Some(12));
    assert_eq!(diagnostic.span(), span(2, 12, 13));
}

#[test]
fn deeply_nested_errors_carry_no_parser_frames() {
    let source = "func f(x) {\n  while (x > 0) {\n    if x == 1 {\n      { var m = {\"a\" = 1, \"b\" 2}; }\n    }\n  }\n}";
    let error = load_script(source);
    let diagnostic = single(&error);

    assert_eq!(diagnostic.message, "expected '=' after a map key");
    assert_eq!(
        diagnostic.detail.as_deref(),
        Some("found number '2'; write entries as {key = value}")
    );
    assert_eq!(diagnostic.line(), Some(4));
    assert_eq!(diagnostic.column(), Some(31));
}

#[test]
fn program_mode_parse_errors_are_single_diagnostics() {
    let error = load_program("func main() {\n  var x = 1\n  return x;\n}");
    let diagnostic = single(&error);

    assert_eq!(diagnostic.message, "missing ';' after variable declaration");
    assert_eq!(
        diagnostic.detail.as_deref(),
        Some("expected ';', found 'return'")
    );
    assert_eq!(diagnostic.line(), Some(2));
    assert_eq!(diagnostic.column(), Some(11));

    let error = load_program("print(1);");
    let diagnostic = single(&error);
    assert_eq!(diagnostic.message, "program mode only accepts declarations");
    assert!(diagnostic.detail.is_some());
    assert_eq!(diagnostic.line(), Some(1));
    assert_eq!(diagnostic.column(), Some(1));
}

#[test]
fn errors_at_the_end_of_the_source_point_at_the_last_token() {
    let error = load_script("var x = 1;\nvar y = (x +");
    let diagnostic = single(&error);

    assert_eq!(diagnostic.message, "expected expression");
    assert_eq!(diagnostic.detail.as_deref(), Some("found end of input"));
    assert_eq!(diagnostic.line(), Some(2));
    assert_eq!(diagnostic.column(), Some(12));
    assert_eq!(diagnostic.span(), span(2, 12, 13));
}

#[test]
fn a_hint_keeps_the_original_error_as_detail() {
    let error = load_script("print(1)\nprint;");
    let diagnostic = single(&error);

    assert_eq!(
        diagnostic.message,
        "identifier 'print' after an expression is read as an infix operation; if it starts a new statement, add ';' before it"
    );
    assert_eq!(diagnostic.detail.as_deref(), Some("expected expression"));
    assert_eq!(diagnostic.line(), Some(2));
    assert_eq!(diagnostic.column(), Some(1));
    assert_eq!(diagnostic.span(), span(2, 1, 6));
}

#[test]
fn the_parser_functions_return_the_same_diagnostic() {
    let tokens = lex_source("return 1 == 2 == 3;".to_string(), SOURCE_ID).unwrap();
    let error = match parse_script(tokens) {
        Ok(ast) => panic!("expected an error, got {:?}", ast),
        Err(e) => e,
    };
    let diagnostic = single(&error);

    assert_eq!(diagnostic.message, "equality comparisons do not chain");
    assert!(
        diagnostic
            .detail
            .as_deref()
            .unwrap()
            .starts_with("'==' cannot follow another '==' or '!='")
    );
    assert_eq!(diagnostic.span(), span(1, 15, 17));
}

#[test]
fn tab_indented_lines_have_a_column() {
    let error = load_script("func f() {\n\treturn 1\n\t}");
    let diagnostic = single(&error);

    assert_eq!(diagnostic.span(), span(2, 9, 10));
    assert_eq!(
        diagnostic.to_string(),
        "2:9: missing ';' after return statement: expected ';', found '}'"
    );
}

// ---------------------------------------------------------------- tabs

/// The (line, column, length) of every token of `source`.
fn positions(source: &str) -> Vec<(usize, Option<usize>, Option<usize>)> {
    match lex_source(source.to_string(), SOURCE_ID) {
        Ok(tokens) => tokens
            .iter()
            .map(|token| {
                let position = &token.position;
                (position.line, position.column, position.length)
            })
            .collect(),
        Err(e) => panic!("expected {:?} to lex, got {:?}", source, e),
    }
}

fn at(line: usize, column: usize, length: usize) -> (usize, Option<usize>, Option<usize>) {
    (line, Some(column), Some(length))
}

#[test]
fn a_tab_separates_words() {
    assert_eq!(
        positions("var\tx = 1;"),
        vec![
            at(1, 1, 3),
            at(1, 5, 1),
            at(1, 7, 1),
            at(1, 9, 1),
            at(1, 10, 1)
        ]
    );
    assert_eq!(
        positions("return\tabc\t;"),
        vec![at(1, 1, 6), at(1, 8, 3), at(1, 12, 1)]
    );

    let source = "var\tx = 1;\nreturn\tx;";
    match FireEnv::new().load_script_from_source(SOURCE_ID, source) {
        Ok(_) => {}
        Err(e) => panic!("expected {:?} to load, got {}", source, e),
    }
}

#[test]
fn a_tab_counts_as_one_column() {
    // At the start of a line, and in the middle of one.
    assert_eq!(
        positions("a\n\t\tbc\t\t12\n d"),
        vec![at(1, 1, 1), at(2, 3, 2), at(2, 7, 2), at(3, 2, 1)]
    );
}

#[test]
fn tabs_in_comments_count_as_one_column() {
    // After a comment, inside it, and after its line break.
    assert_eq!(positions("a/* c */\tbc"), vec![at(1, 1, 1), at(1, 10, 2)]);
    assert_eq!(positions("/*\tc\t*/ bc"), vec![at(1, 9, 2)]);
    assert_eq!(positions("/*\t\n\tc */\tbc"), vec![at(2, 7, 2)]);
    assert_eq!(
        positions("a\t//\tc\t\n\tbc"),
        vec![at(1, 1, 1), at(2, 2, 2)]
    );
}

#[test]
fn tabs_in_strings_are_kept_and_count_as_one_column() {
    // The length of a string token includes its quotes.
    assert_eq!(positions("\t\"a\tb\"\tcd"), vec![at(1, 2, 5), at(1, 8, 2)]);
    assert_eq!(
        positions("\"\t\n\tb\"\tcd"),
        vec![(1, Some(1), None), at(2, 5, 2)]
    );

    let tokens = lex_source("\"a\tb\"".to_string(), SOURCE_ID).unwrap();
    assert!(
        matches!(&tokens[0].value, FireToken::StringLiteral(text) if text == "a\tb"),
        "{:?}",
        tokens[0].value
    );
}

#[test]
fn errors_after_a_tab_point_at_the_token() {
    let error = load_script("var x =\t300b;");
    assert_eq!(single(&error).span(), span(1, 9, 13));

    let error = load_script("const c = 1;\n\t/*\t*/\tc = \"\t\";");
    let diagnostic = single(&error);
    assert_eq!(diagnostic.message, "cannot assign to 'c'");
    assert_eq!(diagnostic.line(), Some(2));
    assert_eq!(diagnostic.column(), Some(8));
}

// ---------------------------------------------------------------- lexical

#[test]
fn lexical_errors_are_diagnostics_with_the_token_span() {
    let error = load_script("var x = 1;\nvar y = 300b;");
    let diagnostic = single(&error);

    assert_eq!(diagnostic.kind, FireDiagnosticKind::Lexical);
    assert_eq!(diagnostic.message, "invalid number literal");
    assert_eq!(
        diagnostic.detail.as_deref(),
        Some("found '300b': the value does not fit in its type")
    );
    assert_eq!(diagnostic.span(), span(2, 9, 13));

    let error = load_script("var z = 2 ^ 3;");
    let diagnostic = single(&error);
    assert_eq!(diagnostic.message, "'^' is not an operator in Fire");
    assert_eq!(diagnostic.column(), Some(11));
}

#[test]
fn the_first_lexical_error_is_reported() {
    let error = load_script("var a = 1x;\nvar b = 2y;");
    let diagnostic = single(&error);

    assert_eq!(diagnostic.line(), Some(1));
}

// ---------------------------------------------------------------- semantic

#[test]
fn generator_errors_are_semantic_diagnostics() {
    let error = load_script("const c = 1;\nc = 2;");
    let diagnostic = single(&error);

    assert_eq!(diagnostic.kind, FireDiagnosticKind::Semantic);
    assert_eq!(diagnostic.message, "cannot assign to 'c'");
    assert_eq!(
        diagnostic.detail.as_deref(),
        Some("it is declared const (declare it with 'var' to reassign it)")
    );
    assert_eq!(diagnostic.line(), Some(2));
    assert_eq!(diagnostic.column(), Some(1));
    assert!(!format!("{:?}", error).contains("CannotMutateImmutable"));
}

#[test]
fn independent_errors_stay_a_list_without_duplicates_or_frames() {
    let a = FirePosition::new(SOURCE_ID, 1, Some(1));
    let b = FirePosition::new(SOURCE_ID, 3, Some(5));

    let error = FireError::Stack(vec![
        FireError::CannotMutateImmutable,
        FireError::new_positioned_message("first".to_string(), a.clone()),
        FireError::InvalidState("failed while generating generate_statement".to_string()).push(
            FireError::new_positioned_message("first".to_string(), a.clone()),
        ),
        FireError::new_positioned_error(FireError::SyntaxError("second".to_string()), b.clone()),
    ]);

    let diagnostics = FireDiagnostic::collect(FireDiagnosticKind::Semantic, error);
    let texts: Vec<String> = diagnostics.iter().map(|d| d.to_string()).collect();

    assert_eq!(
        texts,
        vec![
            "1:1: first".to_string(),
            "1:1: failed while generating generate_statement".to_string(),
            "3:5: second".to_string(),
        ]
    );
    assert!(
        diagnostics
            .iter()
            .all(|d| d.kind == FireDiagnosticKind::Semantic)
    );

    match FireDiagnostic::into_error(
        FireDiagnosticKind::Semantic,
        FireError::Stack(vec![
            FireError::new_positioned_message("x".to_string(), a.clone()),
            FireError::new_positioned_message("y".to_string(), b.clone()),
        ]),
    ) {
        FireError::Diagnostics(list) => assert_eq!(list.len(), 2),
        other => panic!("expected a list, got {:?}", other),
    }
}

// ---------------------------------------------------------------- rendering

#[test]
fn hosts_render_diagnostics_with_their_own_source_names() {
    let error = load_script("var a = 1;\nvar b = a\nvar c = 2;");
    let diagnostic = single(&error);

    assert_eq!(
        diagnostic.render("main.fire"),
        "main.fire:2:9: missing ';' after variable declaration: expected ';', found 'var'"
    );
    assert_eq!(
        error.to_string(),
        "2:9: missing ';' after variable declaration: expected ';', found 'var'"
    );
    assert_eq!(
        diagnostic.text(),
        "missing ';' after variable declaration: expected ';', found 'var'"
    );

    let boxed: Box<dyn std::error::Error> = Box::new(error.clone());
    assert_eq!(boxed.to_string(), error.to_string());
}

#[test]
fn runtime_errors_are_not_diagnostics() {
    let error = match FireEnv::new().run_function_from_source(
        "return func() { return 1 / 0; };",
        vec![],
        SOURCE_ID,
    ) {
        Ok(value) => panic!("expected a runtime error, got {:?}", value),
        Err(e) => e,
    };

    assert!(error.diagnostics().is_empty(), "{:?}", error);
}

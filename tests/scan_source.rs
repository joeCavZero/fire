//! `scan_source`: the tokens, comments and errors of a source that may be
//! incomplete, as an editor needs them.

use fire::core::*;
use fire::lexer::*;

const SOURCE_ID: usize = 7;
const SAMPLE: &str = include_str!("../fire-highlighting/examples/sample.fire");

fn scan(source: &str) -> FireScan {
    scan_source(source, SOURCE_ID)
}

/// Each token as `line:column text`, strings in quotes.
fn tokens(scan: &FireScan) -> Vec<String> {
    scan.tokens
        .iter()
        .map(|token| {
            let text = match &token.value {
                FireToken::Identifier(name) => name.clone(),
                FireToken::StringLiteral(text) => format!("{:?}", text),
                FireToken::IntLiteral(number) => number.to_string(),
                other => format!("{:?}", other),
            };
            let position = &token.position;
            format!("{}:{} {}", position.line, position.column.unwrap(), text)
        })
        .collect()
}

/// Only the strings, as `tokens` writes them.
fn strings(scan: &FireScan) -> Vec<String> {
    tokens(scan)
        .into_iter()
        .filter(|token| token.ends_with('"'))
        .collect()
}

fn assert_same_as_lex_source(source: &str) {
    let expected = match lex_source(source.to_string(), SOURCE_ID) {
        Ok(tokens) => tokens,
        Err(e) => panic!("expected {:?} to lex, got {}", source, e),
    };
    let scan = scan(source);

    assert_eq!(format!("{:?}", scan.tokens), format!("{:?}", expected));
    assert!(scan.errors.is_empty(), "{:?}", scan.errors);
}

// ---------------------------------------------------------------- fields

#[test]
fn a_valid_source_has_the_tokens_of_lex_source() {
    assert_same_as_lex_source(SAMPLE);
    assert_same_as_lex_source("var a = \"one\n  two // no\n\"; /* c */ var b = #\"x \"y\" z\"#;\n");
    assert_same_as_lex_source("var\ta = 1; // the end");
    assert_eq!(scan(SAMPLE).unfinished, None);
}

#[test]
fn an_empty_source_has_nothing() {
    for source in ["", " \n\t\n"] {
        let scan = scan(source);
        assert!(scan.tokens.is_empty());
        assert!(scan.comments.is_empty());
        assert!(scan.errors.is_empty());
        assert_eq!(scan.unfinished, None);
    }
}

#[test]
fn invalid_tokens_are_skipped_and_all_reported() {
    let source = "a = 12abc;\nb ^ 2;";
    let scan = scan(source);

    assert_eq!(
        tokens(&scan),
        [
            "1:1 a",
            "1:3 Equals",
            "1:10 Semicolon",
            "2:1 b",
            "2:5 2",
            "2:6 Semicolon"
        ]
    );
    assert_eq!(scan.unfinished, None);

    let errors: Vec<String> = scan.errors.iter().map(|e| e.to_string()).collect();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0], "1:5: invalid number literal: found '12abc'");
    assert!(errors[1].starts_with("2:3: '^' is not an operator in Fire"));

    assert_eq!(scan.errors[0].kind, FireDiagnosticKind::Lexical);
    assert_eq!(
        scan.errors[0].span(),
        Some(FireSpan {
            source_id: SOURCE_ID,
            line: 1,
            start_column: 5,
            end_column: 10,
        })
    );

    // The first one is what lex_source returns.
    match lex_source(source.to_string(), SOURCE_ID) {
        Ok(_) => panic!("expected an error"),
        Err(e) => assert_eq!(e.to_string(), errors[0]),
    }
}

#[test]
fn comments_keep_their_text_and_position() {
    let scan = scan("//! top\r\na; /// é \n\t/* one\n two */ b /**/ //\n\"// no\" ////x");

    let comments: Vec<_> = scan
        .comments
        .iter()
        .map(|comment| {
            let position = &comment.position;
            assert_eq!(position.id, SOURCE_ID);
            (
                comment.text.as_str(),
                (position.line, position.column.unwrap(), position.length),
                comment.end_line,
            )
        })
        .collect();

    assert_eq!(
        comments,
        [
            ("//! top", (1, 1, Some(7)), 1),
            ("/// é ", (2, 4, Some(6)), 2),
            ("/* one\n two */", (3, 2, None), 4),
            ("/**/", (4, 11, Some(4)), 4),
            ("//", (4, 16, Some(2)), 4),
            ("////x", (5, 9, Some(5)), 5),
        ]
    );
    assert_eq!(
        tokens(&scan),
        ["2:1 a", "2:2 Semicolon", "4:9 b", "5:1 \"// no\""]
    );
}

#[test]
fn unfinished_is_what_is_open_at_the_end() {
    let cases = [
        ("a // b", Some(FireUnfinished::LineComment)),
        ("a //", Some(FireUnfinished::LineComment)),
        ("a // b\n", None),
        ("a /", None),
        ("a /* b", Some(FireUnfinished::BlockComment)),
        ("a /*/", Some(FireUnfinished::BlockComment)),
        ("a /* \"b\" // c\n", Some(FireUnfinished::BlockComment)),
        ("a /* b */", None),
        ("a = \"", Some(FireUnfinished::String)),
        ("a = \"b // c", Some(FireUnfinished::String)),
        ("a = \"b\\", Some(FireUnfinished::String)),
        ("a = \"b\\\"", Some(FireUnfinished::String)),
        ("a = \"b\"", None),
        ("a = #\"b\"", Some(FireUnfinished::String)),
        ("a = #\"b\"#", None),
        ("a = 12abc; \"b", Some(FireUnfinished::String)),
        ("a = \"one\ntwo\" // b", Some(FireUnfinished::LineComment)),
    ];

    for (source, expected) in cases {
        assert_eq!(scan(source).unfinished, expected, "{:?}", source);
    }
}

#[test]
fn an_unclosed_block_comment_takes_the_rest() {
    let scan = scan("a;\n/* b\n\"c\n");

    assert_eq!(tokens(&scan), ["1:1 a", "1:2 Semicolon"]);
    assert_eq!(scan.comments.len(), 1);
    assert_eq!(scan.comments[0].text, "/* b\n\"c\n");
    assert_eq!(scan.comments[0].position.line, 2);
    assert_eq!(scan.comments[0].end_line, 4);
    assert_eq!(scan.unfinished, Some(FireUnfinished::BlockComment));
}

// ---------------------------------------------------------------- unclosed quotes

#[test]
fn an_unclosed_quote_only_damages_its_line() {
    let lines = ["a = \"one\";", "b = \"two\";", "c = \"three\";"];
    let expected = ["1:5 \"one\"", "2:5 \"two\"", "3:5 \"three\""];

    for broken in 0..lines.len() {
        let mut source = lines;
        let without_quote = lines[broken].replacen("\";", ";", 1);
        source[broken] = &without_quote;

        let mut strings_expected = expected.map(str::to_string);
        strings_expected[broken] = strings_expected[broken].replacen("\"", "\u{0}", 1);
        strings_expected[broken] = strings_expected[broken]
            .replace('"', ";\"")
            .replace('\u{0}', "\"");

        let scan = scan(&(source.join("\n") + "\n"));
        assert_eq!(strings(&scan), strings_expected);
        assert!(scan.errors.is_empty(), "{:?}", scan.errors);
        assert_eq!(scan.unfinished, None);

        // Three tokens a line and the `;` of the lines that are right.
        assert_eq!(scan.tokens.len(), 3 * 3 + 2);
    }
}

#[test]
fn an_unclosed_hash_string_only_damages_its_line() {
    // At the start, in the middle and at the end.
    let scan_start = scan("a = #\"x \"y\" z;\nb = \"p\";\nc = \"q\";");
    assert_eq!(
        strings(&scan_start),
        ["1:5 \"x \\\"y\\\" z;\"", "2:5 \"p\"", "3:5 \"q\""]
    );
    assert_eq!(scan_start.unfinished, None);

    let scan_middle = scan("a = #\"x \"y\"\"#;\nb = #\"p;\nc = \"q\";");
    assert_eq!(
        strings(&scan_middle),
        ["1:5 \"x \\\"y\\\"\"", "2:5 \"p;\"", "3:5 \"q\""]
    );
    assert_eq!(scan_middle.unfinished, None);

    let scan_end = scan("a = #\"x\"#;\nb = \"p\";\nc = #\"q;");
    assert_eq!(strings(&scan_end), ["1:5 \"x\"", "2:5 \"p\"", "3:5 \"q;\""]);
    assert_eq!(scan_end.unfinished, Some(FireUnfinished::String));
}

#[test]
fn a_missing_quote_that_leaves_a_valid_source_goes_unnoticed() {
    // lex_source accepts these, so scan_source has to agree with it.
    assert_same_as_lex_source("a = #\"x;\nb = #\"y\"#;");
    assert_same_as_lex_source("a = \"x;\nb = \"http://y\";");
}

#[test]
fn an_escape_does_not_carry_a_string_over_its_line() {
    let scan = scan("a = \"x\\\nb = \"y\";");
    assert_eq!(strings(&scan), ["1:5 \"x\"", "2:5 \"y\""]);
}

#[test]
fn a_string_of_several_lines_is_kept_while_nothing_is_wrong() {
    let whole = "a = \"one\ntwo\";\nb = \"three\";\n";
    let scan_whole = scan(whole);
    assert_eq!(strings(&scan_whole), ["1:5 \"one\\ntwo\"", "3:5 \"three\""]);
    assert_eq!(scan_whole.tokens[2].position.length, None);

    // With an unclosed quote elsewhere, it is read line by line as well.
    let broken = scan(&format!("{whole}c = \"four;\nd = 1;\n"));
    assert_eq!(
        tokens(&broken),
        [
            "1:1 a",
            "1:3 Equals",
            "1:5 \"one\"",
            "2:1 two",
            "2:4 \";\"",
            "3:1 b",
            "3:3 Equals",
            "3:5 \"three\"",
            "3:12 Semicolon",
            "4:1 c",
            "4:3 Equals",
            "4:5 \"four;\"",
            "5:1 d",
            "5:3 Equals",
            "5:5 1",
            "5:6 Semicolon",
        ]
    );
}

// ---------------------------------------------------------------- prefixes

#[test]
fn every_prefix_of_the_sample_can_be_scanned() {
    const THREADS: usize = 4;

    std::thread::scope(|scope| {
        for first in 0..THREADS {
            scope.spawn(move || {
                for (end, _) in SAMPLE.char_indices().skip(first).step_by(THREADS) {
                    check_prefix(&SAMPLE[..end]);
                }
            });
        }
    });
}

fn check_prefix(prefix: &str) {
    let scan = scan(prefix);
    let last_line = prefix.matches('\n').count() + 1;

    for token in &scan.tokens {
        assert!(token.position.line <= last_line);
    }
    for comment in &scan.comments {
        assert!(comment.end_line <= last_line);
    }
}

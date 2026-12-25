use crate::core::*;
use crate::lexer::*;

#[derive(Debug)]
pub enum LexerCallbackResponse {
    Token(String),
    String(String),
    Comment { text: String, end_line: usize },
}

/// Where a string without its closing quote ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StringLimit {
    /// At the end of the source: a string may span lines.
    Source,
    /// At the end of its line, even when a later line has a closing quote.
    Line,
}

/// Splits `source` into tokens. `id` is the source id every position (and
/// every diagnostic) carries. On failure, returns the first lexical error as a
/// single `FireError::Diagnostic`.
pub fn lex_source(source: String, id: usize) -> Result<Vec<FirePositionedToken>, FireError> {
    let scan = read_source(&source, id, StringLimit::Source);

    match scan.errors.into_iter().next() {
        Some(error) => Err(FireError::Diagnostic(error)),
        None => Ok(scan.tokens),
    }
}

/// Reads the whole source once, skipping the invalid tokens.
pub(super) fn read_source(source: &str, id: usize, string_limit: StringLimit) -> FireScan {
    let mut tokens: Vec<FirePositionedToken> = Vec::new();
    let mut comments: Vec<FireComment> = Vec::new();
    let mut errors: Vec<FireDiagnostic> = Vec::new();

    let unfinished = lex_source_fn(source, string_limit, |res, line, column, length| {
        let pos = FirePosition::new(id, line, Some(column)).with_length(length);

        match res {
            LexerCallbackResponse::Token(t) => {
                match FirePositioned::<FireToken>::from_string(t, pos.clone()) {
                    Ok(ptk) => tokens.push(ptk),
                    Err(e) => errors.extend(FireDiagnostic::collect(
                        FireDiagnosticKind::Lexical,
                        FireError::new_positioned_error(e, pos),
                    )),
                }
            }
            LexerCallbackResponse::String(s) => {
                tokens.push(FirePositioned::<FireToken>::new_string(s, pos))
            }
            LexerCallbackResponse::Comment { text, end_line } => comments.push(FireComment {
                text,
                position: pos,
                end_line,
            }),
        }
    });

    FireScan {
        tokens,
        comments,
        errors,
        unfinished,
    }
}

/// The lexer loop: calls `f` for each token, string and comment, in order, and
/// returns what was still open at the end of `source`.
fn lex_source_fn<F>(source: &str, string_limit: StringLimit, mut f: F) -> Option<FireUnfinished>
where
    F: FnMut(LexerCallbackResponse, usize, usize, Option<usize>),
{
    let mut special_tokens = vec![
        "=", ".", "..", "...", ":", ";", ",", "(", ")", "{", "}", "[", "]", "<", ">", "<=", ">=",
        "==", "!=", "+", "-", "*", "**", "/", "%", "+=", "-=", "*=", "**=", "/=", "%=", "++", "--",
        "&", "|", "&&", "||", "!", "?", "->", "@", "$",
    ];
    let mut string_separators = vec![("\"", "\""), ("#\"", "\"#")];

    const LINE_COMMENT: &str = "//";
    const MULTI_LINE_COMMENT: (&str, &str) = ("/*", "*/");
    const SPACE: char = ' ';
    const TAB: char = '\t';
    const NEW_LINE: char = '\n';
    const SCAPE_CHARACTER: char = '\\';

    special_tokens.sort_by(|a, b| b.len().cmp(&a.len()));
    string_separators.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    let src = source.replace("\r", "");
    let bytes_len = src.len();

    let mut i: usize = 0;

    let mut actual_line: usize = 1;
    let mut actual_column: usize = 1;

    let mut token_acc = String::new();
    let mut token_start_column: usize = 1;

    let mut unfinished: Option<FireUnfinished> = None;

    while i < bytes_len {
        let ch = src[i..].chars().next().unwrap_or('\0');
        let ch_len = ch.len_utf8();

        if token_acc.is_empty() {
            token_start_column = actual_column;
        }

        if ch == NEW_LINE {
            flush_token(&mut token_acc, token_start_column, actual_line, &mut f);
            token_start_column = 1;
            token_acc.clear();
            actual_line += 1;
            actual_column = 1;
            i += ch_len;
            continue;
        }

        if ch == SPACE || ch == TAB {
            flush_token(&mut token_acc, token_start_column, actual_line, &mut f);
            token_start_column = actual_column;
            actual_column += 1;
            i += ch_len;
            continue;
        }

        if starts_with_at(&src, i, LINE_COMMENT) {
            flush_token(&mut token_acc, token_start_column, actual_line, &mut f);
            token_acc.clear();
            token_start_column = actual_column;

            // The line break is left for the loop.
            let end = line_end(&src, i);
            let text = &src[i..end];
            f(
                LexerCallbackResponse::Comment {
                    text: text.to_string(),
                    end_line: actual_line,
                },
                actual_line,
                actual_column,
                single_line_length(text),
            );

            if end == bytes_len {
                unfinished = Some(FireUnfinished::LineComment);
            }
            advance_position_by_str(text, &mut actual_line, &mut actual_column);
            i = end;
            continue;
        }

        if starts_with_at(&src, i, MULTI_LINE_COMMENT.0) {
            flush_token(&mut token_acc, token_start_column, actual_line, &mut f);
            token_acc.clear();
            token_start_column = actual_column;

            let start = i;
            let mut closed = false;
            i += MULTI_LINE_COMMENT.0.len();

            while i < bytes_len {
                if starts_with_at(&src, i, MULTI_LINE_COMMENT.1) {
                    i += MULTI_LINE_COMMENT.1.len();
                    closed = true;
                    break;
                }
                let c = src[i..].chars().next().unwrap_or('\0');
                i += c.len_utf8();
            }

            if !closed {
                unfinished = Some(FireUnfinished::BlockComment);
            }

            let consumed = &src[start..i];
            let start_line = actual_line;
            let start_col = actual_column;
            advance_position_by_str(consumed, &mut actual_line, &mut actual_column);
            f(
                LexerCallbackResponse::Comment {
                    text: consumed.to_string(),
                    end_line: actual_line,
                },
                start_line,
                start_col,
                single_line_length(consumed),
            );
            continue;
        }

        if let Some((open, close)) = find_separator_at(&src, i, &string_separators) {
            flush_token(&mut token_acc, token_start_column, actual_line, &mut f);
            token_acc.clear();

            let start_line = actual_line;
            let start_col = actual_column;

            let limit = match string_limit {
                StringLimit::Source => bytes_len,
                StringLimit::Line => line_end(&src, i),
            };

            let (inner_end, end) =
                match read_delimited_end(&src[..limit], i, open, close, SCAPE_CHARACTER) {
                    Some(end) => (end - close.len(), end),
                    None => {
                        if limit == bytes_len {
                            unfinished = Some(FireUnfinished::String);
                        }
                        (limit, limit)
                    }
                };

            let consumed = &src[i..end];
            advance_position_by_str(consumed, &mut actual_line, &mut actual_column);

            let inner = &src[i + open.len()..inner_end];
            let mut content = unescape_string(inner, SCAPE_CHARACTER);
            if content.len() >= 2 && content.starts_with('"') && content.ends_with('"') {
                content = content[1..content.len() - 1].to_string();
            }
            f(
                LexerCallbackResponse::String(content),
                start_line,
                start_col,
                single_line_length(consumed),
            );

            i = end;
            continue;
        }

        if token_acc.is_empty() {
            match read_number_at(&src, i) {
                Some((num, consumed)) => {
                    let col = actual_column;
                    f(
                        LexerCallbackResponse::Token(num.clone()),
                        actual_line,
                        col,
                        Some(num.chars().count()),
                    );

                    i += consumed;
                    actual_column += num.chars().count();
                    continue;
                }
                None => {}
            }
        }

        if let Some(tok) = find_special_at(&src, i, &special_tokens) {
            flush_token(&mut token_acc, token_start_column, actual_line, &mut f);
            token_acc.clear();

            let col = actual_column;
            f(
                LexerCallbackResponse::Token(tok.to_string()),
                actual_line,
                col,
                Some(tok.chars().count()),
            );

            i += tok.len();
            actual_column += tok.len();
            continue;
        }

        token_acc.push(ch);
        actual_column += 1;
        i += ch_len;
    }

    flush_token(&mut token_acc, token_start_column, actual_line, &mut f);

    unfinished
}

/// The index of the first line break of `s` from `start` on, or its length.
fn line_end(s: &str, start: usize) -> usize {
    match s[start..].find('\n') {
        Some(offset) => start + offset,
        None => s.len(),
    }
}

fn starts_with_at(s: &str, idx: usize, pat: &str) -> bool {
    s.as_bytes()
        .get(idx..idx + pat.len())
        .map(|b| b == pat.as_bytes())
        .unwrap_or(false)
}

fn find_special_at<'a>(s: &str, idx: usize, specials: &'a [&'a str]) -> Option<&'a str> {
    for tok in specials {
        if starts_with_at(s, idx, tok) {
            return Some(*tok);
        }
    }
    None
}

fn find_separator_at<'a>(
    s: &str,
    idx: usize,
    seps: &'a [(&'a str, &'a str)],
) -> Option<(&'a str, &'a str)> {
    for (open, close) in seps {
        if starts_with_at(s, idx, open) {
            return Some((*open, *close));
        }
    }
    None
}

fn read_delimited_end(
    s: &str,
    start: usize,
    open: &str,
    close: &str,
    escape: char,
) -> Option<usize> {
    if !starts_with_at(s, start, open) {
        return None;
    }

    let mut i = start + open.len();
    let mut escaped = false;

    while i < s.len() {
        let ch = s[i..].chars().next().unwrap_or('\0');
        let l = ch.len_utf8();

        if escaped {
            escaped = false;
            i += l;
            continue;
        }

        if ch == escape {
            escaped = true;
            i += l;
            continue;
        }

        if starts_with_at(s, i, close) {
            return Some(i + close.len());
        }

        i += l;
    }

    None
}

fn advance_position_by_str(consumed: &str, line: &mut usize, col: &mut usize) {
    for ch in consumed.chars() {
        if ch == '\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
    }
}

fn flush_token<F>(token_acc: &mut String, token_start_column: usize, actual_line: usize, f: &mut F)
where
    F: FnMut(LexerCallbackResponse, usize, usize, Option<usize>),
{
    if token_acc.is_empty() {
        return;
    }
    let col = token_start_column;
    let tok = std::mem::take(token_acc);
    let length = tok.chars().count();
    f(
        LexerCallbackResponse::Token(tok),
        actual_line,
        col,
        Some(length),
    );
}

/// The number of characters of `text` when it fits on one line.
fn single_line_length(text: &str) -> Option<usize> {
    if text.contains('\n') {
        None
    } else {
        Some(text.chars().count())
    }
}
fn unescape_string(s: &str, escape: char) -> String {
    let mut out = String::new();
    let mut it = s.chars();

    while let Some(ch) = it.next() {
        if ch != escape {
            out.push(ch);
            continue;
        }

        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),

            Some('x') => {
                let h1 = match it.next() {
                    Some(v) => v,
                    None => {
                        out.push('x');
                        continue;
                    }
                };

                let h2 = match it.next() {
                    Some(v) => v,
                    None => {
                        out.push('x');
                        out.push(h1);
                        continue;
                    }
                };

                let hex = format!("{}{}", h1, h2);

                match u8::from_str_radix(&hex, 16) {
                    Ok(byte) => out.push(byte as char),

                    Err(_) => {
                        out.push('x');
                        out.push(h1);
                        out.push(h2);
                    }
                }
            }

            Some(other) => out.push(other),
            None => break,
        }
    }

    out
}

fn is_ascii_digit(ch: char) -> bool {
    ch >= '0' && ch <= '9'
}

fn peek_char_at(s: &str, idx: usize) -> Option<char> {
    match s.get(idx..) {
        Some(slice) => slice.chars().next(),
        None => None,
    }
}

fn read_number_at(s: &str, start: usize) -> Option<(String, usize)> {
    let first = match peek_char_at(s, start) {
        Some(v) => v,
        None => return None,
    };

    // Number literal precisa começar com número.
    // Portanto: .5 NÃO é número aqui.
    if !is_ascii_digit(first) {
        return None;
    }

    let mut i = start;
    let mut out = String::new();

    // parte inteira: 1, 10, 1_000, 1___
    while let Some(ch) = peek_char_at(s, i) {
        if is_ascii_digit(ch) || ch == '_' {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    // parte decimal: 1.0, 1_._0, 1.0__
    let has_decimal_dot = match peek_char_at(s, i) {
        Some('.') => match peek_char_at(s, i + 1) {
            Some('.') => false,
            _ => true,
        },
        _ => false,
    };

    if has_decimal_dot {
        out.push('.');
        i += '.'.len_utf8();

        while let Some(ch) = peek_char_at(s, i) {
            if is_ascii_digit(ch) || ch == '_' {
                out.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    // sufixo: i, i8, i16, u, u32, f32, f64...
    //
    // Aqui o lexer consome letras e números depois do literal.
    // Assim, "10abc" vira um único token "10abc",
    // e o Token::from_string pode retornar:
    // invalid number literal: 10abc
    while let Some(ch) = peek_char_at(s, i) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    Some((out, i - start))
}

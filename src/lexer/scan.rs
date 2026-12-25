use crate::core::*;
use crate::lexer::*;

/// A comment of the source, with its delimiters (`// text`, `/* text */`).
#[derive(Debug, Clone)]
pub struct FireComment {
    pub text: String,
    /// Where it starts. The length is `None` when it spans several lines.
    pub position: FirePosition,
    /// The line where it ends (the line break is not part of a line comment).
    pub end_line: usize,
}

/// What was still open at the end of a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireUnfinished {
    /// `"...` or `#"...`: its token is the last of the scan.
    String,
    /// `//...` without a line break after it: the last comment of the scan.
    LineComment,
    /// `/*...`: the last comment of the scan.
    BlockComment,
}

/// Everything the lexer finds in a source, valid or not.
#[derive(Debug, Clone)]
pub struct FireScan {
    /// The valid tokens; the invalid ones are skipped.
    pub tokens: Vec<FirePositionedToken>,
    pub comments: Vec<FireComment>,
    /// One diagnostic for each invalid token.
    pub errors: Vec<FireDiagnostic>,
    pub unfinished: Option<FireUnfinished>,
}

/// Reads a source that may be incomplete or wrong, such as one being edited.
/// It never fails; for a valid source, `tokens` are the ones of `lex_source`.
///
/// Strings may span lines, so a missing quote would swap strings and code in
/// the rest of the source. When a string is left open or a token is invalid,
/// the source is read again with every string ending, at most, at the end of
/// its line, and the whole result is the one of that second reading.
pub fn scan_source(source: &str, id: usize) -> FireScan {
    let scan = read_source(source, id, StringLimit::Source);

    if scan.errors.is_empty() && scan.unfinished != Some(FireUnfinished::String) {
        return scan;
    }

    read_source(source, id, StringLimit::Line)
}

# Compile errors

Loading a source (`load_script_from_source`, `load_program_from_source`,
`load_function_from_source`, `run_function_from_source` and their `_using`
variants) runs the lexer, the parser, the optimizer and the generator. When
one of them fails, the host receives a `FireError` that carries
**diagnostics**: what is wrong, where, and nothing about the compiler's
internals. The parser does not report which of its functions were running.

| Stage            | Error                                                    |
|------------------|----------------------------------------------------------|
| lexer, parser    | always one `FireError::Diagnostic`                       |
| optimizer, generator | `FireError::Diagnostic`, or `FireError::Diagnostics` when there are several independent errors (never empty, no duplicates) |

`error.diagnostics()` returns them as a slice in both cases (and an empty slice
for runtime errors, which are not diagnostics).

## `FireDiagnostic`

| Field / method   | Meaning                                                              |
|------------------|----------------------------------------------------------------------|
| `kind`           | `Lexical`, `Syntax` or `Semantic`                                    |
| `message`        | short: `missing ';' after expression statement`                      |
| `detail`         | optional, what was expected and found or how to fix it: `expected ';', found '}'` |
| `position`       | `Option<FirePosition>`: always set for lexical and syntax errors     |
| `source_id()`    | the `position_id` the host passed when loading the source            |
| `line()`         | counted from 1                                                       |
| `column()`       | counted from 1, a tab counts as 1 character; `None` when the position was not built from a token |
| `span()`         | `Option<FireSpan>`: `source_id`, `line`, `start_column..end_column` (end exclusive) of the token the diagnostic points at, when its column and length are known |
| `text()`         | `message: detail`                                                    |
| `render(name)`   | `name:line:column: message: detail`                                 |

`Display` for a diagnostic (and for a `FireError` that holds diagnostics) is
`line:column: message: detail`. `FireError` implements `std::error::Error`.

The source id is the host's: it can map each id to a file name and use
`render`, or build its own output from the fields.

```rust
match env.load_program_from_source(&source, MAIN_FILE_ID) {
    Ok(unit) => { /* run it */ }
    Err(error) => {
        for diagnostic in error.diagnostics() {
            eprintln!("{}", diagnostic.render("main.fire"));
            // main.fire:2:12: missing ';' after expression statement: expected ';', found '}'
        }
    }
}
```

## Positions

- A missing `;` points at the last token of the unterminated statement, so the
  error is on the statement's line, not on the line of the next token.
- An error found at the end of the source points at the last token, with the
  detail `found end of input`.
- When the lexer finds several invalid tokens, the first one is reported.
- When a likely cause is known, it is the message and the error found by the
  parser becomes the detail: `print(1)\nprint;` reports
  `identifier 'print' after an expression is read as an infix operation; if it
  starts a new statement, add ';' before it` with the detail
  `expected expression`.

## For embedders of the compiler stages

`lex_source`, `parse_script` and `parse_program` return the same single
diagnostic as the load functions; `optimize_ast` and `generate_ast_using`
return semantic diagnostics. Code inside the compiler can still raise any
`FireError`; `FireDiagnostic::collect(kind, error)` (or
`FireDiagnostic::into_error`) turns it into diagnostics: positions are attached
to their messages, errors that only name a category (`CannotMutateImmutable`)
are dropped when a message explains them, and repeated diagnostics are kept
once.

Runtime errors are unchanged by this: they are the other `FireError`
variants.

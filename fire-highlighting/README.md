# fire-highlighting

Syntax highlighting for the Fire language in VS Code. The grammar covers only
the **core language**, exactly as the Fire lexer and parser read it. Names
defined by an ecosystem built on Fire (library functions, modules, special
methods) are not special: they appear as ordinary identifiers and calls.

## Files

| File | What it is |
|------|------------|
| `package.json` | the extension: language `fire` (`.fire`, `.fir`) and grammar `source.fire` |
| `language-configuration.json` | comments, brackets, auto-closing and surrounding pairs, Enter after `///` and `//!` |
| `syntaxes/fire.tmLanguage.json` | the TextMate grammar |
| `examples/sample.fire` | a valid Fire program using every construct the grammar knows |
| `examples/sample.fire.snap` | the expected scopes of `sample.fire` (snapshot test) |

## What is highlighted

- `//` line comments and `/* */` block comments (block comments do not nest).
  A line comment that starts with `///` or `//!` (not `////`) gets the scope
  `comment.line.documentation.fire`; to the Fire lexer it is an ordinary
  comment.
- Strings `"..."` and `#"..."#` (the second may contain `"`), with escapes
  `\n \t \r \0 \\ \" \' \xHH`; any other `\c` is an escape for `c`.
- Numbers: `1`, `1_000`, `1i`, `10u`, `255b`, `1.5`, `1.`, `1_._0`, `2.5f64`,
  `1.0f32`. The `f32` / `f64` suffixes need a `.` (`3f32` is rejected by the
  lexer, so it is marked invalid, as is any other suffix).
- `true`, `false`, `nil`.
- Control keywords: `if else while for loop break continue return match try`.
- Declaration keywords: `var func oper mod type` (`storage.type`), `const`
  (`storage.modifier`), `as`.
- `each` and `in` are not reserved: only `for each <names> in` highlights them.
- Built-in types: `int uint byte f32 f64 bool string any vec map thread`, and
  `func oper mod type nil` inside type hints or used as type values.
- Type hints after `:` in `var` / `const`, parameters, fields, `as`
  declarations and `for each`, and after `->` for return types, including
  unions `int|string`, `vec[T]`, `map[K -> V]` and module paths `geo:Point`.
- `func name(params)`, `oper name(params)`, `type Name`, `mod name`: the
  declared name; parameters (and `...` for a variadic one).
- Calls `name(...)` and `obj.method(...)`.
- Module access `a:b` (`entity.name.namespace`) versus field access `a.b`
  (`variable.other.property`); constructions `Point:{...}` and
  `geo:Point:{...}` with the type highlighted.
- Operators: `.. ... ++ -- = += -= *= /= %= **= == != < <= > >= & && | || !
  + - * / % ** ->`. `^ ~ ? @ $` are not Fire tokens and are marked invalid.

## Install locally

Either copy (or link) this folder into your VS Code extensions folder and
restart VS Code:

```sh
cp -r fire-highlighting ~/.vscode/extensions/fire-highlighting
# or: ln -s "$PWD/fire-highlighting" ~/.vscode/extensions/fire-highlighting
```

or build a `.vsix` package and install it:

```sh
cd fire-highlighting
npx @vscode/vsce package --allow-missing-repository --skip-license
code --install-extension fire-highlighting-0.2.0.vsix
```

Open any `.fire` / `.fir` file. Use **Developer: Inspect Editor Tokens and
Scopes** from the command palette to see the scope under the cursor.

## Test

The snapshot test runs the grammar over `examples/sample.fire` and compares
the scopes with `examples/sample.fire.snap`:

```sh
cd fire-highlighting
npm install
npm test               # fails if the scopes changed
npm run test:update    # accept the new scopes after a deliberate change
```

Review the snapshot diff before accepting it. `vscode-tmgrammar-test` is a dev
dependency of this folder only; it is not part of the Fire Cargo project.

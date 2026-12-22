# Declaration and assignment

Every statement below ends with `;`.

## Variable declarations

```fire
var a, b = 10, 20;
var a: int, b: string = 1, "hi";   // one type hint per name
var x, y;                          // both nil
const a, b = 1;                    // b is a nil constant
```

- **Missing values** are `nil`, also for `const` (the constant is `nil`).
  `const` still requires `=`: `const a, b;` is an error.
- **Extra values** are a compile error:
  `var a, b = 1, 2, 3;` → `too many values: 2 names but 3 values`.
  Functions return a single value, so an extra value is never needed and is
  almost always a mistake. The error points at the first extra value.
- Every value is evaluated, left to right, **before** any name exists. With
  shadowing, `var a, b = b, a;` reads the outer `a` and `b`.
- The same rules apply in functions, scripts, program mode (globals), `mod`
  bodies and `type` bodies (each name becomes a field).

## Multiple assignment

```fire
a, b = b, a;                 // swap
x, p.x, v[i], m:n = 1, 2, 3, 4;
a, b = 1;                    // b = nil
```

- Valid targets: `x`, `object.field`, `vector[index]`, `map[key]`, `module:member`.
- The whole right-hand side is evaluated (left to right) before the first
  assignment. Targets are then assigned left to right, and each target's
  object/index is evaluated at its turn: `i, v[i] = 1, 9;` assigns `i = 1`
  and then `v[1] = 9`.
- Missing values are `nil`; extra values are an error (as in declarations).
- `a, b;` without `=` is an error.

## Multiple compound assignment

```fire
a, b += 1, 2;     // a += 1; b += 2
```

Works with `+=`, `-=`, `*=`, `/=`, `**=` and `%=`. It needs exactly one value
per target (`a, b += 1;` is an error: there is no sensible value to fill the
gap with). All values are evaluated first as well: `a, b += b, a;` uses the
old values of `a` and `b`.

## Increment and decrement

```fire
i++;                          // i += 1;
i--;                          // i -= 1;
o.count++; v[0]--; m:total++;
for (var i = 0; i < n; i++) { }
```

- `x++;` and `x--;` are statements, sugar for `x += 1;` and `x -= 1;`. They
  accept the same targets as assignment, so they respect `const` and
  frozen values, and go through the host's custom add / subtract hooks, like
  `+=` / `-=`.
- Postfix only, and only as a statement or as a `for` step.
- `++` and `--` are always a single token. These are syntax errors, each with
  its own message:
  - `--x;` / `++x;`: not prefix operators.
  - `var y = i++;`, `f(i++);`, `return i--;`: not expressions.
  - `a--b;`: write `a - (-b)` to subtract a negative value.
  - `x+++y;`, `x++ + 1;`: nothing may follow `x++`.
  - `a, b++;`: one target only (write `a, b += 1, 1;`).
- Double negation is written `-(-x)`.

## Return

Functions return a single value. `return a, b;` is an error; return a vector
or a map instead.

## `as` as a statement

Declaration sugar:

```fire
import("io") as io;          // var io = import("io");
import("io") as const io;    // const io = import("io");
foo() as a, b: int;          // var a, b: int = foo();  (b = nil)
```

A statement is an `as` declaration when it ends exactly in
`as [const] name [: T] (, name [: T])* ;`. The left side is a single
expression (`x, y as a;` is an error).

## `as` in an expression: conversion

Anywhere else, `as` always converts:

```fire
var s = 1 as string;
var p = obj as Point;
var q = obj as geometry:Point;
var v = list as vec;
f(p as Point);
p as Point == q;             // expression (conversion), not a declaration
```

The target is always a **type expression**, written in a single form:
`as string`, never `as type string` (an error with a message). `as type` alone
converts to the type `type`. Calls and arbitrary values are not targets
(`x as get_type()` is an error).

Note: `p as Point;` on its own is the declaration form, because it is exactly
`expr as name;`. When `Point` is a type visible in scope (declared with
`type`, in this or an outer scope, or globally), the statement is an error
instead of a declaration that hides the type. To convert, use the result in an
expression: `var q = p as Point;`. To shadow the type on purpose, write
`var Point = p;`; once `Point` is a variable, `p as Point;` declares again.

`as` binds looser than unary `-` and `!` but tighter than the binary
operators: `-1 as uint` is `(-1) as uint` (an error, since `-1` is not a
uint), `a * b as T` is `a * (b as T)`, and `-a ** 2` is still `-(a ** 2)`.

## Declarations create new bindings

Every `var` and `const` declaration creates a new binding; only assignment
changes an existing one. So a `const` declared inside a loop body is a fresh
constant on each iteration:

```fire
for each v in xs { const c = v * 2; ... }       // fine on every iteration
while i < n { const step = i; i++; }             // fine
```

- Assigning to a const is an error (`c = 1;`, `c += 1;`, `c++;`), in the same
  scope or anywhere it is visible.
- Shadowing works in the same scope and in inner scopes: `const c = 1;
  var c = 2; c = 3;` is valid (the second `c` is a new, mutable binding).
- In the bytecode, declarations use `BindLocal` (new binding) and assignments
  use `StoreLocal`. Assignment to a const local is rejected when the code is
  compiled ("cannot assign to 'c': it is declared const").

## Const names and frozen values

Two independent things decide what can change.

**`const` protects a name.** A variable, global, module member or type field
declared `const` cannot be reassigned (`=`, `+=`, `++`, ...). `x as const y;`
and the variables of `for each` are const too; `var`, `x as y;` and function
parameters can always be reassigned. `const` says nothing about the value,
which can still change:

```fire
const v = [1];
v[0] = 2;                       // fine
v = [3];                        // error: v is const

var a = v;                      // the same vector
a[0] = 5;                       // fine: v[0] is 5 too
a = [9];                        // fine: a now holds another vector

type P { const id = 1; const tags = []; }
var p = P:{};
p.id = 2;                       // error: const field
```

Reading, storing, passing, spreading or returning a value never makes it
const, and does not remember that it came from a const name. Numbers, bools
and `nil` are copied; everything else is shared by reference, by locals and
globals alike (`const c = [[1]]; var g = c;` is one vector with two names).

**Freezing protects a value.** A vector, map or object can be frozen by the
host: the language has no syntax or method for it, so how Fire code asks for
it is up to the ecosystem (see [embedding.md](embedding.md)). Any change to a
frozen value is an error, whichever name, item or field leads to it:

```fire
// `freeze` stands for a function given by the host.
var f = freeze([[1], 2]);
f[1] = 3;                       // error: cannot modify a frozen vector
f[0][0]++;                      // error: freezing is deep
var w = [f[0]];
w[0][0] = 9;                    // error: still the frozen vector
w[0] = 5;                       // fine: w is not frozen
f = [7];                        // fine: f is a var, it now holds another vector
```

| Declaration             | `x = ...` | `x[0] = ...` |
|-------------------------|-----------|--------------|
| `var x = [1];`          | yes       | yes          |
| `const x = [1];`        | no        | yes          |
| `var x = freeze([1]);`  | yes       | no           |
| `const x = freeze([1]);`| no        | no           |

- Freezing is deep through vectors, maps and objects. It does not enter types,
  modules, functions or threads, and there is no way to undo it.
- Strings are not frozen, not even inside a frozen vector: `f[0][0] = "x"`
  works when `f[0]` is a string, because it changes the string and not `f`.

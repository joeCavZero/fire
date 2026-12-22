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
  accept the same targets as assignment, so they respect `const` (including
  deep const) and go through the host's custom add / subtract hooks, like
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

## Bindings and read-only values

Two separate things decide what can change:

1. **The binding** (the name). Whether a name can be reassigned is decided only
   by how it was declared. `var`, `x as y;` and function parameters can always
   be reassigned; `const`, `x as const y;` and `for each` variables never can.
   The value a name was initialized with does not matter.
2. **The value it refers to.** A container (vector, map, object, module)
   reached through a `const` is read only, deeply. That mark travels with the
   reference, so any binding holding it, `var` or parameter, still cannot
   change the container.

```fire
mod m { const x = 1; }
var a = m:x;  a = 3;            // fine: a copy of the number, in a var

const v = [1];
var b = v[0]; b = 3;            // fine
var c = v;    c = [2];          // fine: c now holds another vector
var d = v;    d[0] = 1;         // error: d refers to the const vector

func f(p) { p = 3; }            // fine for any argument, f(m:x) included
func g(p) { p[0] = 1; }         // g(v) is an error: v is read only

const k = 1;  k = 2;            // error: k is const
```

The mark also stays when the reference is stored in a mutable container (an
item of a vector or map, a field of an object or type, a member of a module)
and read back. It belongs to the stored value, not to the place that holds it,
so that place can still be given another value:

```fire
const c = [[1]];
var w = [c[0]];
w[0][0] = 9;                    // error: w[0] refers to a value of c
w[0] = 5;                       // fine: only replaces the item of w

o.x = c[0];                     // o is a mutable object
o.x[0] = 9;                     // error
o.x = 5;                        // fine: x is not declared const

func g(all...) { all[0][0] = 9; }   // g(c[0]) and g(c...) are errors
```

A field or member declared `const` is different: the place itself can never be
reassigned, and the container it holds is read only.

Scalars (numbers, bools, nil) are always copied into the new binding, so a
copy is never read only. Fields of a const object and keys of a const map
work the same way: `var a = o.x; a = 5;` is fine, `var b = o; b.x = 2;` is not.


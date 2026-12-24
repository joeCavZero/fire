# Operators

## No implicit conversion

Fire never converts a value to another type on its own. Both operands of an
arithmetic or comparison operator must have the same type. To mix types,
convert one side explicitly with `as`.

```fire
1 + 1.5;            // error: cannot apply '+' to int and f32
1 as f32 + 1.5;     // 2.5
1 + 1.5 as int;     // 2

1 == 1.0;           // error: cannot apply '==' to int and f32
1 < (2 as uint);    // error: cannot apply '<' to int and uint
```

This applies to every numeric type (`int`, `uint`, `byte`, `f32`, `f64`), to
`+ - * / % **`, to compound assignments (`x += 0.5` on an int is an error), and
to `== != < <= > >=`.

An `int` raised to a negative exponent is an error, because the result would
not be an `int`. Convert first: `(x as f32) ** (n as f32)`.

Ordering values that have no order (`1 < "a"`, `true > false`) is an error.

## Equality

`==` and `!=` are strongly typed: comparing values of two different types is a
runtime error, never `false`.

```fire
1 == 1.0;           // error: cannot apply '==' to int and f32
1 == "1";           // error: cannot compare int and string with '=='
true != 1;          // error: cannot compare bool and int with '!='
1 == 1;             // true
"a" != "b";         // true
```

The one exception is `nil`: any value may be compared with `nil`. Only `nil`
equals `nil`, so `x == nil` is `true` exactly when `x` is nil, whatever the
type of `x` (vectors, maps, objects and functions included).

```fire
1 == nil;           // false
[1] != nil;         // true
nil == nil;         // true
```

`match` compares its value with each arm using `==`, so an arm of a different
type than the value (other than `nil`) is the same error.

Numbers, strings, bools and types are compared by value. All other values
(vectors, maps, objects, functions, operations, modules and threads) are
compared by **identity**: they are equal only when both sides are the very same
value. The content is never looked at.

```fire
var a = [1];
var b = a;
a == b;             // true: b is the same vector
[1] == [1];         // false: two vectors
a != [1];           // true
a == "a";           // error: cannot compare vector and string with '=='
```

Two objects are both objects even when they come from different types, so
comparing them is `false`, not an error.

The host can give these values another equality, for all of them or only for
some types (see [Embedding hooks](embedding.md)); its comparison then comes
before identity. `==` and `!=` are customized separately.

### Strings

`+` does not join strings. Concatenation is only written with `..`, and both
sides must be strings:

```fire
"a" + "b";              // error: cannot apply '+' to string and string; concatenate strings with '..'
"a" .. "b";             // "ab"
"n=" .. (n as string);  // convert other values with 'as string'
1 .. 2;                 // error
```

Strings are **immutable**. `s[i]` reads one character, as a new string;
writing by index is an error, wherever the string is stored (`v[0][0] = "x"`
too). Build another string and reassign the name instead:

```fire
var s = "ab";
var t = s;
s[0] = "x";             // error: strings are immutable: build a new one with '..'
s = "x" .. s[1];        // fine: s is "xb", t is still "ab"
```

Custom operation hooks registered by the host (`FireUnit::register_custom_add`,
`register_custom_concat`, ...; see [Embedding hooks](embedding.md)) still
handle values the built-in operators do not support.

## No bitwise operators

Fire has no native bitwise operators. `&` and `|` are the non-short-circuit
logical operators and only accept bools (`&&` and `||` short-circuit).
`1 & 2` is an error, and `^`, `~`, `<<` and `>>` are not operators: `1 ^ 2`
fails with "'^' is not an operator in Fire".

## Unary operators

`!` only negates bools and unary `-` only negates `int`, `f32` and `f64`.
`!1` fails with "cannot apply unary '!' to int"; `-x` on a uint or byte points
to a conversion (`-(x as int)`).

## Arithmetic errors

Integer arithmetic is checked. A result that does not fit in the operands'
type, and a division or remainder by zero (integers and floats), are errors
that name the operation, its values and the type:

```fire
255b + 1b;   // arithmetic overflow: the result of 255b + 1b (both byte) does not fit in byte, which holds 0b to 255b
0u - 1u;     // arithmetic overflow: the result of 0u - 1u (both uint) does not fit in uint ...
1 / 0;       // division by zero: 1 / 0 (both int)
```

## try

`try` takes exactly one call: a postfix expression ending in a function or
method call, or an infix operation call (`try a op b`, both operands postfix
expressions). Anything else is a parse error at the expression after `try`:

```fire
try f();
try obj.method(1);
try v[0]();
try x is int;        // operation call
try 1 + 2;           // error: 'try' must be followed by a call
```

The call ends the `try`: `try f() == 1` is `(try f()) == 1`. The `else`
fallback is a unary expression: `try f() else 0 == 0` is
`(try f() else 0) == 0`, and `try f() else -1` works. Use parentheses for a
larger fallback: `try f() else (a + b)`.

## Precedence of comparisons

As in C, Java, Rust and JavaScript, the ordering comparisons `<`, `<=`, `>`,
`>=` bind tighter than the equality comparisons `==` and `!=`:

```fire
1 < 2 == true;      // (1 < 2) == true
a < b != c > d;     // (a < b) != (c > d)
```

From loosest to tightest:

| Operators                 | Notes                              |
|---------------------------|------------------------------------|
| `\|\|` `\|`                | loosest                            |
| `&&` `&`                  |                                    |
| `==` `!=`                 | do not chain                       |
| `<` `<=` `>` `>=`         | chain                              |
| `a op b`                  | infix operation call (`x is int`)  |
| `..`                      |                                    |
| `+` `-`                   |                                    |
| `*` `/` `%`               |                                    |
| `as`                      |                                    |
| unary `-` `!`             |                                    |
| `**`                      | tightest, right associative        |

`-a ** 2` is `-(a ** 2)`, and `-1 as uint` is `(-1) as uint`.

## Equality does not chain

`a == b == c` (or any mix of `==` and `!=`) is a parse error: it would either
compare `a == b` (a bool) with `c` or mean `a == b & b == c`, and neither is
obvious. Write what you mean:

```fire
a == b == c;        // error: equality comparisons do not chain
(a == b) == c;      // compare the result of a == b with c
a == b & b == c;    // all three equal
```

## Chained comparisons

The ordering comparisons `<`, `<=`, `>` and `>=` can be chained in any
combination:

```fire
a < b < c;          // a < b & b < c
lo <= x < hi;       // lo <= x & x < hi
0 <= i < n >= 1;    // 0 <= i & i < n & n >= 1
```

- Each operand is evaluated once, from left to right: in `1 < f() < 3`, `f`
  is called a single time.
- Like `&`, a chain does not short-circuit: every operand is evaluated and
  every comparison is made, even when an earlier one is already false.
- Each comparison only compares its two neighbours.
- A chain ends at `==` or `!=`: `1 < 2 < 3 == true` is `(1 < 2 < 3) == true`.
- Comparisons bind tighter than `&`, `|`, `&&` and `||`, and looser than
  arithmetic and `..`: `a < b + 1 < c && ok` is `((a < b + 1) & (b + 1 < c)) && ok`.
- Chains are evaluated at runtime, so they work with any values, not only
  constants.

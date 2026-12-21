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

Equality between values of unrelated kinds is not an error: it is `false`
(`1 == nil`, `1 == "1"` and `true == 1` are all `false`, and `!=` is `true`).
Ordering values that have no order (`1 < "a"`, `true > false`) is an error.

### Strings

`+` does not join strings. Concatenation is only written with `..`, and both
sides must be strings:

```fire
"a" + "b";              // error: cannot apply '+' to string and string; concatenate strings with '..'
"a" .. "b";             // "ab"
"n=" .. (n as string);  // convert other values with 'as string'
1 .. 2;                 // error
```

Custom operations (`__add`, `__concat`, ...) provided by the host still
handle values the built-in operators do not support.

## No bitwise operators

Fire has no native bitwise operators. `&` and `|` are the non-short-circuit
logical operators and only accept bools (`&&` and `||` short-circuit).
`1 & 2` is an error, and `^`, `~`, `<<` and `>>` are not operators.

## Chained comparisons

Comparisons can be chained with any combination of `<`, `<=`, `>`, `>=`, `==`
and `!=`:

```fire
a < b < c;          // a < b & b < c
lo <= x < hi;       // lo <= x & x < hi
a == b == c;        // a == b & b == c
1 < 2 == 2 != 3;    // 1 < 2 & 2 == 2 & 2 != 3
```

- Each operand is evaluated once, from left to right: in `1 < f() < 3`, `f`
  is called a single time.
- Like `&`, a chain does not short-circuit: every operand is evaluated and
  every comparison is made, even when an earlier one is already false.
- Each comparison only compares its two neighbours. `1 == 1 == true` is
  `1 == 1 & 1 == true`, which is `false`. Use parentheses to compare a
  comparison's result: `(1 == 1) == true`.
- Comparisons bind tighter than `&`, `|`, `&&` and `||`, and looser than
  arithmetic and `..`: `a < b + 1 < c && ok` is `((a < b + 1) & (b + 1 < c)) && ok`.
- Chains are evaluated at runtime, so they work with any values, not only
  constants.

# Types

## Vector types

A vector type is written `T[]`, for any type `T`:

```fire
var xs: int[] = [1, 2];
var grid: int[][];
var points: Point[];
var remote: geo:Point[];
var kinds: type[];

func first(ps: Point[]) -> Point { return ps[0]; }

var v = list as string[];
var ok = x is int[];
var t = Point[];             // a type value: no `type` prefix needed
```

- The same form is used in type hints, parameters, return types (`->`),
  `type` fields, `as` targets, the operands of `is` / `impls`, and anywhere a
  type value is written in an expression.
- **`[int]` is never a type.** It is always a vector holding the type value
  `int`, for example in `x impls [int, uint]`. Writing `[T]` where a type is
  expected is an error that suggests `T[]`.
- **`type [int]` is no longer used**: write `int[]`. (`type T` still works
  for other type values.)
- **No fixed size.** Vectors grow freely, so `int[3]`, `Point[2]` and
  `int[][4]` are errors.
- Built-in bases (`int[]`, `int[][]`, `type[]`) are constants. For a custom
  base (`Point[]`, `geo:Point[]`, `Point[][]`) the compiler emits
  `CreateVectorType`, which checks at runtime that the base is a type: `x[]`
  where `x` holds `5` fails with `the base of a vector type 'T[]' must be a
  type`.

## Map types

A map type is written `map(K, V)`: keys of type `K`, values of type `V`.
`map` is a keyword.

```fire
var ages: map(string, int) = {"ana" = 31};
var index: map(int, Point[]) = {};
func names(m: map(string, int)) -> string[] { return m.keys() as string[]; }
var copy = data as map(string, int);
var t = map(string, Point);  // a type value
```

Like other type hints, `map(K, V)` in a hint is not checked. Converting with
`as map(K, V)` checks every entry: each key must already have exactly the type
`K` (there is no key conversion) and each value must convert to `V`. See
[maps.md](maps.md).

# Types

## Runtime types of vectors and maps

Vectors and maps have **opaque** runtime types, like `func`: `vec` and `map`.
A runtime type never says what a vector or a map holds.

```fire
var v = list as vec;          // checks that list is a vector
var m = data as map;          // checks that data is a map
var ok = x is vec;            // `is` / `impls` take the same type values
var t = vec;                  // a type value
```

- `x as vec` and `x as map` only check the kind and return **the same value**:
  no copy, no conversion of items, and a frozen value is still frozen.
  Anything else
  (`{} as vec`, `"abc" as vec`, `[1] as map`) fails with `InvalidConversion`.
- `o as P`, for an object `o`, may give a new object. A new object is not
  frozen even when `o` is, but its fields hold the same values as those of `o`,
  so the ones that were frozen still are.
- `vec` and `map` are keywords, like `int` and `func`.
- `T[]` (`int[]`, `Point[]`, `int[][]`) and `map(K, V)` are not types. Writing
  them is a syntax error that points to `vec` / `map`.
- `[int]` is never a type either: it is a vector holding the type value `int`
  (for example `x impls [int, uint]`).

## Type hints

Type hints (`var x: T`, parameters, `->` return types, `type` fields,
`for each` variables) have **no effect at runtime**: they document intent.
Because of that they can say more than a runtime type:

| Hint                      | Meaning                                       |
|---------------------------|-----------------------------------------------|
| `int`, `Point`, `geo:Point` | one type                                    |
| `int\|string`             | either type (a union, any number of `\|`)     |
| `vec`                     | a vector                                      |
| `vec[T]`                  | a vector of `T`                               |
| `map`                     | a map                                         |
| `map[K -> V]`             | a map from `K` to `V`                         |

`T`, `K` and `V` are hints themselves, so unions and nesting work anywhere:

```fire
var x: int|string = 1;
var v: vec[int|string] = [1, "a"];
var m: map[int|string -> int|f32] = {1 = 2.5};
var groups: map[string -> vec[int]] = {};
var maybe: Point|nil = nil;

func names(m: map[string -> int]) -> vec[string] { return m.keys(); }
func f() -> map[string -> int] { return {"a" = 1}; }
```

This detailed syntax is **only accepted in type hints**. In `as` and in the
operands of `is` / `impls` the types are plain: `x as vec[int]`,
`x is map[string -> int]` and `x as map(string, int)` are syntax errors. In an
expression `|` stays the bool operator.

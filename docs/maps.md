# Maps and objects

## Map literals

`{` in an expression always starts a map literal:

```fire
var m = {"a" = 1, "b" = 2};
var empty = {};
```

The key is always an expression. `{k = 1}` uses the **value** of the variable
`k`; a text key is written `{"k" = 1}`. Any expression works:
`{"a" .. "b" = 1, n + 1 = 2}`. Keys and values are evaluated left to right.
Writing the same key twice in one literal is an error.

A `{` that **starts a statement** opens a block, so a map literal cannot start
a statement: `{"a" = 1}.len();` is an error that says so. Wrap the map in
parentheses (`({"a" = 1}).len();`) or assign it first.

## Keys

Only `int`, `uint`, `byte`, `bool` and `string` values are keys. A float,
`nil`, or any other value (vector, map, object, function...) is an error:
`map keys must be int, uint, byte, bool or string, not f32`.

There is no implicit conversion between key types: `1` (int), `1u` (uint) and
`1b` (byte) are three different keys.

## Reading and writing

`m[key]` reads and writes entries. Writing a missing key adds it; reading a
missing key is an error (like an index out of bounds):

```fire
m["c"] = 3;
m["c"] += 1;
m["c"]++;
var x = m["missing"];        // error: the map has no key "missing"
if m.has("missing") { ... }  // check first
```

## Methods

`.` on a map never reaches entries: they are not attributes (`m.a` is an
error, write `m["a"]`). `m.name` looks for, in this order:

1. a native method of the map (the table below);
2. the access hook the host registered for `name`
   (`FireUnit::register_custom_access`, see [embedding.md](embedding.md)).

If there is neither, it is an error, even when the map has an entry with the
key `"name"`. Native methods always win: a hook cannot replace them. Assigning
to `m.name` is always an error.

| Method          | Result                                                     |
|-----------------|------------------------------------------------------------|
| `m.has(key)`    | `true` when the key is present                             |
| `m.remove(key)` | removes the key; `true` if it was present, `false` if not  |
| `m.len()`       | the number of entries, as an `int`                         |
| `m.keys()`      | a new vector with the keys in insertion order              |

## Order

Maps keep insertion order. `keys()` returns the keys in the order they were
first inserted. Overwriting a key keeps its position; removing a key and
inserting it again moves it to the end.

## Iteration

`for each v in m { }` and `for each k, v in m { }` walk a map in insertion
order; inserting or removing keys during the loop is an error. See
[for_each.md](for_each.md).

## Const and frozen maps

`const m = {...};` only prevents `m = ...`: entries can still be set and
removed. A map frozen by the host rejects `m[k] = v`, `m[k] += v`, `m[k]++`
and `m.remove(k)` (even when `k` is not in the map) with "cannot modify a
frozen map", through any reference. Freezing is deep, so
`m["v"][0] = 1` fails too. See [assignment.md](assignment.md).

## References

A map is a reference value: `var n = m;` shares the same map. As with vectors
and objects, `==` compares identity: `m == n` is `true`, and
`{1 = 1} == {1 = 1}` is `false` because they are two maps. The host can provide
another equality (`FireUnit::register_custom_equals` and
`register_custom_not_equals`, see [embedding.md](embedding.md)).

## Objects

Objects only exist through a type construction:

```fire
type Point { var x: int; var y: int; }

var p = Point:{x = 1, y = 2};
var q = geo:Point:{x = 1, y = 2};
```

There is no anonymous object literal: `{x = 1}` is a map whose key is the value
of `x`. Inside a construction the names on the left are always **field names**,
never expressions, so `P:{x = x}` sets the field `x` to the value of the
variable `x`:

```fire
var x = 9;
var p = Point:{x = x, y = 0};   // field x = 9
var m = {x = 1};                // map: key 9 (the value of x)
```

- A construction can only set fields the type declares (including fields of
  its super types): `Point:{z = 1}` is a runtime error, `'z' is not a field of
  this type`.
- Each field is set at most once: `Point:{x = 1, x = 2}` is a syntax error.
- Fields that are not set keep the value the type gives them. A `const` field
  of the type cannot be set by a construction.

Object fields are only reached with `.`: `p.x`, `p.x = 3`. Indexing an object
(`p["x"]`) is an error; use a map for data keyed at runtime.

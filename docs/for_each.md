# `for each`

`for each` walks a vector or a map. It is sugar for a classic `for` over
positions:

```fire
for each v in values { ... }     // value
for each i, v in values { ... }  // index, value
for each v in m { ... }          // value
for each k, v in m { ... }       // key, value
for each v: int in values { ... }  // optional type hints (not checked)
for each k: string, v: vec[int] in m { ... }
```

- With one name you always get the **value**. With two names you get the
  **position** (the index of a vector, the key of a map) and the value.
  There is no `pairs` / `ipairs`.
- `for (` starts a classic `for`; `for each` starts this loop. `each` and `in`
  are only special right there, so they can still be used as names elsewhere.

## Evaluation

The iterable is evaluated **once**, before the first step, and kept in a hidden
local. Reassigning the variable it came from (`v = [100];`) does not change the
loop.

### Vectors

Each step re-reads the vector's length and then reads `values[i]`. There is no
copy and no lock:

- adding elements during the loop extends it;
- removing elements during the loop ends it earlier;
- writing `values[j]` for a later `j` is seen when the loop gets there.

### Maps

Maps are walked in insertion order.

- Changing the value of an existing key during the loop (`m[k] = v * 10;`) is
  allowed.
- **Inserting or removing a key during the loop is a runtime error**:
  `the map gained or lost keys during 'for each'`. The map keeps a counter of
  key insertions and removals, and every step of the loop, including the check
  after the last iteration, compares it with its value when the loop started.
  The error is raised at the next step, so a change followed by `break` or
  `return` in the same iteration is not reported. Removing a key and inserting
  it again still counts as a change.
- To delete while walking, collect the keys first and remove them after the
  loop.

## Loop variables

The loop variables are `const` in the body: `v = 2;` is an error, but the item
itself can be changed (`for each p in points { p.x = 1; }`). Each iteration
binds them again.

- Scalars (`int`, `f32`, `bool`, ...) arrive as copies.
- Strings, vectors, maps and objects arrive as references to the stored value.
  Changing one changes the item of the container, unless the item is frozen or
  a string, which never changes
  (see [assignment.md](assignment.md)).
- To replace an item, write through the container:
  `for each i, x in xs { xs[i] = x * 2; }`.
- The loop variables live in the loop's own scope: they shadow outer names and
  do not exist after the loop.

## Control flow

`break` leaves the loop, `continue` moves to the next position, and `return`
leaves the function, as in other loops. Loops can be nested, including with
the same names.

## Other values

Only vectors and maps can be iterated. Anything else (string, object, number,
nil...) is a runtime error, for example
`'for each' iterates vectors and maps; this value is a string`.

## Bytecode

The VM instructions behind it:

| Instruction | Stack                                       |
|-------------|---------------------------------------------|
| `IterStart` | `iterable` → `iterable, version`            |
| `IterNext`  | `iterable, version, index` → `bool`         |
| `IterKey`   | `iterable, index` → `index or key`          |
| `IterValue` | `iterable, index` → `value`                 |
| `BindLocal` | `value` → (binds a local, whatever it held)  |

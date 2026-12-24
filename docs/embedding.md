# Embedding hooks

The Fire core knows no special method names: there is no built-in `__add`,
`__str`, `__eq` or similar. When a built-in operation does not support its
operands, the core asks the host through hooks registered on the `FireUnit`.
Which names, methods or conventions a hook looks for is up to the host (the
ecosystem built on top of the core).

- An **operator hook** is a resolver. It receives the operands (as arguments
  of a native call) and returns the function to call; the core then calls that
  function with the same operands. A host can, for example, look up a method
  in the left operand under whatever name its conventions use.
- The **access hook** for `name` is the native function that `x.name` evaluates
  to. In `x.name(a)` it receives `x` as argument 0, followed by the call's
  arguments.
- The **call hook** receives the value being called and returns the function
  to call instead.

| Hook                                           | Called when                                                      |
|------------------------------------------------|------------------------------------------------------------------|
| `register_custom_access(env, name, f)`         | `x.name` finds no field / member / native map method called `name` |
| `register_custom_call(f)`                      | a value that is not a function is called                          |
| `register_custom_add` / `_subtract` / `_multiply` / `_divide` / `_power` / `_remainder` | the arithmetic operator does not support its operands |
| `register_custom_negate` / `register_custom_not` | unary `-` / `!` does not support its operand                    |
| `register_custom_concat`                       | `..` does not support its operands                                |
| `register_custom_and` / `register_custom_or`   | `&` / `\|` does not support its operands                          |
| `register_custom_equals` / `_not_equals`       | `==` / `!=` between values not compared by value (vectors, maps, objects, functions, ...); may return nil, see below |
| `register_custom_greater_than` / `_greater_equals_than` / `_less_than` / `_less_equals_than` | the ordering has no built-in meaning |

The **equality hooks** come before the default, which is identity (see
[operators.md](operators.md)):

- Like other operator hooks, they return the function that compares the
  operands. They may also return `nil`, meaning "no comparison for these
  values": the default then applies, so a hook can handle only some types.
- They also receive operands of different types (`[1] == "a"`), except where
  the core compares both by itself. If the hook returns `nil`, or there is no
  hook, that is an error.
- `==` and `!=` are separate: registering only one does not change the other,
  and `!=` is never computed from the `==` hook. Register both to keep them
  consistent. `match` uses `==`.

Hooks never override the language's own rules: mixed numeric types are still
an error (no implicit conversion), comparing two different built-in types
(`1 == "1"`) with `==` is still an error, and comparing anything with `nil`
never reaches a hook.

On a map, `m.name` looks for the native methods (`has`, `remove`, `len`,
`keys`) first and the access hook second, so a hook registered under one of
those names is never used for maps. Entries are never attributes: a hook is
found even when the map has an entry with the same name, and without a hook
`m.name` is an error. See [maps.md](maps.md).

`const` only protects names, fields and members, so a hook does not have to
care about it: its arguments never carry a const mark. A hook that changes its
argument must respect frozen values, which the accesses below do for it.

Compound assignments (`+=`, ...) and `x++` / `x--` go through the same hooks
as the operator they stand for.

## Frozen values

Vectors, maps and objects can be frozen: any later change is an error, through
every reference. The core has no syntax or method for it; the host decides how
to offer it.

```rust
unit.register_immutable_native_function(env, "freeze", |ctx| {
    let cell = ctx.get_arg_cell(0).ok_or(FireError::ExpectedReference)?.clone();
    ctx.env_mut().freeze(cell.value())?;
    Ok(cell)
})?;
```

- `env.freeze(&cell)` freezes the value `cell` refers to and everything reached
  through the items and fields of vectors, maps and objects. It does not enter
  types, modules, functions, operations or threads. Freezing twice is fine, and
  so are cycles. It does nothing to scalars and strings. Nothing unfreezes.
- `env.is_frozen(&cell)` tells whether the value itself can no longer change:
  `true` for a frozen value and for every string, `false` for scalars.
- To change a value, use one of these. They return `Result<&mut FireValue,
  FireError>` and refuse a frozen value or a string with
  `FireError::FrozenValue`:
  - `ctx.get_arg_value_mut(i)`, `ctx.get_value_mut(ptr)`;
  - `ctx.get_left_value_mut()` and `ctx.get_right_value_mut()` in operations;
  - `env.modify_heap(ptr)`, which the others use.

  An argument that is missing or is a scalar is `FireError::ExpectedReference`.
- `error.is_frozen_value()` recognizes the error, also inside a position or a
  stack of errors. Assigning a const field or member is a different error,
  `FireError::CannotMutateImmutable`.

**Accesses that ignore the frozen state.** These are reachable through
`ctx.env_mut()` and give the raw value without any check, so a host that uses
them must call `is_frozen` first. Never change a string this way: every name
that holds it would see the change.

- `env.get_heap_mut(ptr)`;
- `env.get_coloured_heap_mut(ptr)`;
- `env.heap_mut()`, the whole heap.

Copying is not a change: a value cloned into a new heap slot is not frozen,
while the values it refers to are the same ones, frozen or not.

## Globals in the heap

The heap slot of a global declared in a program, or registered with
`register_mutable_*`, stores a cell: the scalar, or a reference to the value.
`env.resolve_cell(&cell)` follows it to the value itself. The arguments of a
native function are already resolved.

## Compile errors

Loading a source that does not compile returns diagnostics (message, detail,
source id, line, column and span), one per syntax error. See
[errors.md](errors.md).

## Calling Fire code from a native function

A native function can call a Fire function (or any callable value) back with
`call_function_sync(env, thread, unit, callable, args)`, which runs it to
completion on the same thread and returns its result.

If the called code fails and no `try` inside it handles the error, only the
frames and stack values of that nested call are removed, and the error comes
back as `Err`. The native function can handle it, or return it: then it is an
ordinary error of the native call, and a `try` around that call takes its
`else` (`try f() else 0`). A `try` of the code that called the native function
is never used from inside the nested call, so the thread's state stays
consistent at every level of nesting.

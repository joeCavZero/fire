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
| `register_custom_equals` / `_not_equals`       | `==` / `!=` has no built-in meaning (vectors, maps, objects, ...) |
| `register_custom_greater_than` / `_greater_equals_than` / `_less_than` / `_less_equals_than` | the ordering has no built-in meaning |

Hooks never override the language's own rules: mixed numeric types are still
an error (no implicit conversion), comparing two different built-in types
(`1 == "1"`) with `==` is still an error, and comparing anything with `nil`
never reaches a hook.

On a map, `m.name` looks for the native methods (`has`, `remove`, `len`,
`keys`) first and the access hook second, so a hook registered under one of
those names is never used for maps. Entries are never attributes: a hook is
found even when the map has an entry with the same name, and without a hook
`m.name` is an error. See [maps.md](maps.md).

`const` is deep, and hooks must respect it: when `x` is const, argument 0 of
`x.name(...)` is a `FireBinded::Immutable` cell and `get_arg_value_mut(0)`
returns `None`. A hook that changes `x` through `env_mut()` must check the cell
first and return `FireError::CannotMutateImmutable`; one that returns a value
stored inside a const `x` must return it as `FireBinded::Immutable`.

Compound assignments (`+=`, ...) and `x++` / `x--` go through the same hooks
as the operator they stand for.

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

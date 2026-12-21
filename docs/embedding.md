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
- The **access hook** for `name` returns the value of `x.name` itself (often a
  native function, so `x.name(...)` works).
- The **call hook** receives the value being called and returns the function
  to call instead.

| Hook                                           | Called when                                                      |
|------------------------------------------------|------------------------------------------------------------------|
| `register_custom_access(env, name, f)`         | `x.name` finds no field / member called `name` (not for maps)    |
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

Compound assignments (`+=`, ...) and `x++` / `x--` go through the same hooks
as the operator they stand for.

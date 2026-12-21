# Program mode

A program is a list of top-level declarations (`var`, `const`, `func`,
`oper`, `type`, `mod`). Every top-level name is a global, visible from
everywhere in the program, including declarations above it.

## Initialization order

The program's initializer runs the declarations in three passes:

1. `func` and `oper`: they only create values and run no code.
2. `type` and `mod`, in the order they appear. Field defaults and module
   member initializers may call any function of the program.
3. `var` and `const`, in the order they appear.

So a global may use any function, operation, type or module wherever it is
declared:

```fire
var total = sum(1, 2);               // fine: sum is ready before any var
func sum(a, b) { return a + b; }

var origin = Point:{x = 0, y = 0};   // fine: Point is ready before any var
type Point { var x; var y; }
```

A `var` / `const` that reads another `var` / `const` declared **below** it
runs before that one is initialized. This is an error that names the global,
not a silent `nil`:

```fire
var x = y + 1;   // error: 'y' is used before it is initialized
var y = 1;
```

The same error happens when the read is indirect (`var x = f();` where `f`
reads `y`), or when a type or module initializer reads a `var` / `const`.
Move the declaration that is used above the one that uses it. Once the
initializer has run, functions read every global normally.

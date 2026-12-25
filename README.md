<div align="center">
  <img src="docs/assets/fire-logo.png" width="400" />
</div>

<h1 align="center">FIRE</h1>

<p align="center">
An embeddable programming language core written in Rust.
</p>

<p align="center">
Fast - Simple - Extensible - Portable
</p>

<p align="center">
  <a href="https://github.com/joeCavZero/fire/actions/workflows/tests.yml"><img src="https://github.com/joeCavZero/fire/actions/workflows/tests.yml/badge.svg?branch=dev" alt="Tests" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
</p>

---

## About

Fire is a programming language made to be embedded in Rust applications. This
repository is the language itself: the lexer, the parser, the optimizer, the
bytecode compiler and the virtual machine, as a Rust library with no
dependencies. The core has no `print` and no `import`. The application that
embeds it decides what a program can use.

There is no executable here. To run `.fire` files, use
[Axol](https://github.com/joeCavZero/axol), the ecosystem built on Fire, with a
standard library and a package manager.

## Features

- No implicit type conversion: `1 + 1.5` is an error, `1 as f32 + 1.5` is not.
- Optional type hints. They document the code and are not checked.
- Types with fields, methods and inheritance.
- Modules.
- Vectors, and maps that keep insertion order.
- Errors handled with `try ... else`.
- Integer arithmetic checked for overflow.
- Compile errors and runtime errors with line and column.
- Green threads, run by the virtual machine. The host decides how a program
  starts them.
- A garbage collector with limits the host can set.
- Hooks for the host to define operators, calls and member access for values
  the core does not handle.

## A taste of the language

`print` is not part of the language: here, the host provides it.

```fire
func classify(n: int) -> string {
    if n < 0 {
        return "negative";
    } else if n == 0 {
        return "zero";
    }
    return "positive";
}

func risky(n) {
    return 10 / n;
}

func main() {
    const names = ["a", "b"];               // vector
    var ages = {"ana" = 30, "leo" = 25};    // map
    ages["bia"] = 41;

    for each name, age in ages {
        print(name .. ": " .. (age as string));
    }

    var i = 0;
    while i < 2 {
        print(names[i]);
        i++;
    }

    print(classify(-3));

    const safe = try risky(0) else -1;      // the error becomes -1
    print(safe as string);
}
```

## Using Fire in a Rust project

Fire is not on crates.io yet. Add it from GitHub to your `Cargo.toml`:

```toml
[dependencies]
fire = { git = "https://github.com/joeCavZero/fire" }
```

It needs Rust 1.85 or newer.

This is [examples/hello.rs](examples/hello.rs). It gives the program a `print`
function, runs it and reads the value `main` returns:

```rust
use fire::prelude::*;

const PROGRAM: &str = r#"
type Counter {
    var total: int = 0;

    func add(self, n: int) {
        self.total += n;
    }
}

func main() {
    var counter = Counter:{};

    for each n in [1, 2, 3] {
        counter.add(n);
    }

    print("total: " .. (counter.total as string));
    return counter.total;
}
"#;

fn main() -> Result<(), FireError> {
    let mut env = FireEnv::new();

    // What the host offers to the program: here, one function.
    let mut library = FireUnit::library();
    library.register_immutable_native_function(&mut env, "print", |ctx| {
        if let Some(text) = ctx.get_arg_value(0) {
            if let FireValue::Box(FireBox::String(text)) = text.value() {
                println!("{text}");
            }
        }
        Ok(FireBinded::Mutable(FireCell::Nil))
    })?;

    let unit = env.load_program_from_source_using(PROGRAM, &library, 0)?;
    if let Some(init) = unit.init() {
        env.run(init, &unit)?;
    }
    let result = env.run_global_function("main", &unit, vec![])?;
    println!("{:?}", result.value());
    Ok(())
}
```

Run it with:

```sh
cargo run --example hello
```

It prints:

```text
total: 6
Int(6)
```

## Documentation

| File | What it explains |
|------|------------------|
| [assignment.md](docs/assignment.md) | declarations, assignment, `++` and `--`, `as`, and the difference between `const` names and frozen values |
| [embedding.md](docs/embedding.md) | for hosts: operator, call and access hooks, frozen values, reading a source that is being edited, calling Fire from Rust functions, threads, runtime errors, the call limit and the garbage collector |
| [errors.md](docs/errors.md) | compile errors as the host receives them: message, detail, line, column and span |
| [for_each.md](docs/for_each.md) | the `for each` loop over vectors and maps |
| [maps.md](docs/maps.md) | map literals, keys, methods and order, and how objects are built |
| [modules.md](docs/modules.md) | modules, and which of their members can change |
| [operators.md](docs/operators.md) | operators and their precedence, equality, strings, arithmetic errors, `try` and chained comparisons |
| [program.md](docs/program.md) | program mode: top-level declarations and the order they are initialized in |
| [types.md](docs/types.md) | the runtime types `vec` and `map`, and type hints |

## Editor support

[fire-highlighting](fire-highlighting/README.md) is a VS Code extension with
syntax highlighting for Fire.

## Building and testing

```sh
cargo build
cargo test
```

The tests run on Linux, Windows and macOS on every push to the `dev` branch and
on every pull request.

## Status

Version 0.1.0, in development. The language and the Rust API may still change.

## License

Fire is under the [MIT License](LICENSE).

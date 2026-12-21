# Modules

```fire
mod m {
    var count = 0;
    const limit = 10;
    const names = ["a", "b"];
    func f() { ... }
}

m:count = 1;        // var members are mutable
m:count++;
m:limit = 5;        // error: const member
m:names[0] = "z";   // error: const is deep
```

Module members are reached with `:`. A `var` member can be assigned and
changed through. A `const` member is immutable, and deeply so (like any
`const`): it cannot be assigned (`=`, `+=`, `++`) and nothing reached through
it can be changed (`m:names[0] = ...`, `m:table["k"] = ...`, `m:p.x = ...`).
Reading through a mutable module does not lift that.

The same applies to other members declared `const` (`const mod inner { }`
makes the module and its members immutable), to module literals
(`var m = mod { const x = 1; };`), and in script and program mode alike.
`const m = mod { ... };` makes the whole module immutable.

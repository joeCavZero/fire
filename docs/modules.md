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
m:names[0] = "z";   // fine: only the member is const
```

Module members are reached with `:`. A `const` member cannot be assigned
(`=`, `+=`, `++`); a `var` member can. What a member holds can change either
way (`m:names[0] = ...`, `m:table["k"] = ...`, `m:p.x = ...`), unless the
value is frozen (see [assignment.md](assignment.md)).

The same applies to other members declared `const` (`const mod inner { }`
cannot be replaced, and each of its members follows its own declaration), to
module literals (`var m = mod { const x = 1; };`), and in script and program
mode alike. `const m = mod { ... };` makes only the name `m` const.

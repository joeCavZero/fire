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

## Reading a source that is being edited

`lex_source` stops at what is wrong and drops the comments. An editor uses
`scan_source(source, id)`, which never fails and returns a `FireScan`:

| Field        | Meaning                                                           |
|--------------|-------------------------------------------------------------------|
| `tokens`     | the valid tokens, the same as `lex_source` for a valid source; an invalid one (`12abc`, `^`) is skipped |
| `comments`   | each comment: `text` with its delimiters, `position` where it starts, `end_line` where it ends |
| `errors`     | a `FireDiagnostic` for every invalid token                        |
| `unfinished` | what was still open at the end of the text: `String`, `LineComment`, `BlockComment`, or `None` |

To know whether the cursor is inside a string or a comment, pass only the text
up to the cursor and look at `unfinished`:

```rust
let scan = scan_source(&text[..cursor], id);
if scan.unfinished.is_some() {
    return vec![]; // nothing to complete here
}
```

The core gives no meaning to the text of a comment: that is up to the host.

A string may span lines, so a missing quote would swap strings and code from
there on. When a string is left open, or a token is invalid, the source is read
again with every string ending at the end of its line, and all the fields come
from this second reading. The damage then stays in one line, with these
consequences:

- in such a source, a string that does span lines is cut at its first line and
  the others are read as code, which may add errors;
- for the same reason, `unfinished` is `String` only when the string was opened
  on the last line of the text;
- a string without its closing quote is not in `errors`, as `lex_source` accepts
  it too;
- a missing quote goes unnoticed when what is left is still valid for
  `lex_source`: an open `#"` takes everything up to the `"#` of a later string,
  and a `//` inside a later string can become a comment that hides its closing
  quote.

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

What it runs counts for the [limit of steps](#limit-of-steps) of the run in
progress.

Two things do not happen until `call_function_sync` returns, because the
scheduler does not run: no other thread makes progress, and the garbage
collector does not run. A long loop inside such a call keeps everything it
creates until it is over.

## Waiting for another thread

A native function that needs the result of another thread calls
`ctx.wait_for_thread(ptr)` and returns. The value it returns that time is
ignored: when the thread `ptr` is done (finished, failed or cancelled), the
**same call is made again**, with the same arguments, and the result is there.

```rust
fn join(ctx: &mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError> {
    let ptr = thread_argument(ctx)?;

    match thread_result(ctx, ptr) {
        Some(result) => result,          // done: its value or its error
        None => {
            ctx.wait_for_thread(ptr)?;
            Ok(FireBinded::Mutable(FireCell::Nil))
        }
    }
}
```

- The function must do nothing before waiting that cannot be done twice, and
  must only wait while `ptr` is not done.
- `try t.join() else x` works as for any other call.
- It is an error inside `call_function_sync` (the other thread could never
  finish), in an operator or call hook, and for a thread waiting for itself.

`ctx.set_current_thread_state(FireThreadState::Waiting(ptr))` only pauses the
thread after the call: the call has already returned its value.

## Waiting for a resource

`ctx.wait_for_resource(ptr)` waits in the same way for something of the host, such
as a channel or a lock. `ptr` is the value that stands for it: any one in the heap
but a thread. The scheduler does not know when it is ready, so the native function
that makes it ready wakes who waits:

| Call                               | Wakes                                              |
|------------------------------------|----------------------------------------------------|
| `ctx.env_mut().wake_thread(ptr)`   | one of the threads, any of them; whether there was one |
| `ctx.env_mut().wake_threads(ptr)`  | all of them; how many there were                   |

```rust
fn receive(ctx: &mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError> {
    let queue = queue_argument(ctx)?;

    match take_first(ctx, queue) {
        Some(item) => Ok(item),
        None => {
            ctx.wait_for_resource(queue)?;   // called again after a wake
            Ok(FireBinded::Mutable(FireCell::Nil))
        }
    }
}

fn send(ctx: &mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError> {
    let queue = queue_argument(ctx)?;

    add_last(ctx, queue)?;
    ctx.env_mut().wake_thread(queue)?;
    Ok(FireBinded::Mutable(FireCell::Nil))
}
```

- A thread that was woken only runs later, and by then another one may have taken
  what it was waiting for. Being called again, the function has to check
  again and wait again, as `receive` does.
- What was said of `wait_for_thread` holds: nothing before waiting that cannot
  be done twice, and an error inside `call_function_sync` or in a hook.
- Only active threads are woken. While `run_isolated` runs, the threads from outside
  it are not active.
- The value is kept by the garbage collector while a thread waits for it.

### Deadlock

Only running code can wake a thread that waits for a resource. When no thread is
running or sleeping, and at least one waits for a resource, nothing would ever
happen again: the run ends with
`FireError::InvalidState("deadlock: every thread is waiting and none can wake the others")`.
It is an error of the run, not of a thread, so no `try` handles it.

Threads that only wait for each other, or for a paused one, are not detected.

## Runtime errors and the calls in progress

An error that leaves a thread comes as a `FireError::PositionedError` with the
position of the instruction that failed, inside one more `PositionedError` for
each call in progress, from the innermost call to the outermost. The position is
the one of the call. Only the 50 innermost calls are included.

An error that comes out of `call_function_sync` has the calls made inside it;
the calls outside are added if it goes on. The call of a native function that
fails appears twice in a row, as the place of the error and as a call. An error
handled by a `try` in the same run of calls does not pay for any of this.

## Limit of calls

A thread can have 10 thousand calls in progress. One more is
`FireError::StackOverflow`, which a `try` handles like any other error. The
limit is set with `env.set_max_frames(n)`.

It does not protect the native stack: Fire code and native functions that call
each other through `call_function_sync` use the stack of the host at each
level, so a host that allows this should limit the depth itself.

## Limit of steps

A program can run forever: `while true {}`. A host that runs code it does not
trust, or that cannot stop to wait for it, sets the most instructions that a run
can execute:

```rust
env.set_max_steps(Some(1_000_000));

match env.run_global_function("update", &unit, args) {
    Err(e) if e.is_step_limit() => { /* it took too long */ }
    result => { /* as usual */ }
}
```

`None`, the default, is no limit. One instruction more ends the run with
`FireError::StepLimit`, inside the positions of the instruction and of the calls
in progress. `error.is_step_limit()` recognizes it, like `is_frozen_value()`.

- **What counts.** All the threads that run count together, with what native
  functions run through `call_function_sync` or `run_isolated`. Each call of a
  native function is one step, whatever it does.
- **When the count starts again.** At each run that the host starts:
  `run`, `run_global_function`, `run_isolated`, `run_scheduler` or
  `call_function_sync` called from outside any other run. One started by a native
  function uses what is left of the run it is in. `run_function_from_source`
  makes two runs: the source, then the function it returns. A new limit is used
  from the next run on.
- **No `try` handles it.** Once the limit is reached, no other instruction
  executes. If a native function hides the error of what it ran, the run still
  ends with it.
- **The threads.** All the active threads fail with the error, also the ones that
  slept or waited, and those left by earlier runs: any of them may be the one that
  never ends. Those outside a `run_isolated` are not touched. The environment, the
  globals and the values stay as they were, good for the next run.

It is not a limit of time:

- a native function that takes long **is not interrupted**. The count is only
  checked before each instruction, so a host function that may take long needs a
  limit of its own;
- a thread that sleeps, or that waits for one that is paused, executes nothing.

## Threads and their turns

The scheduler runs up to 64 instructions of a thread before it goes to the next
one. The turn ends earlier when the thread finishes, fails, sleeps, waits, is
paused, calls `ctx.yield_now()`, or when it is time to collect by what was
created. With a collector interval of zero, a turn is one instruction.

A program cannot count on where a turn ends.

## Garbage collector

The scheduler collects, between two turns, when **any** of these holds:

| Reason | Default | Set with |
|--------|---------|----------|
| values created since the last collection | 100 thousand, or as many as it left | `set_garbage_collector_min_values` |
| bytes created since the last collection | 32 MB, or as many as it left | `set_garbage_collector_min_bytes` |
| time since the last collection | 120 seconds; zero collects always | `set_garbage_collector_interval` |

The first two use the larger of the two numbers, so a program with a lot of
live data does not collect all the time.

Bytes are an estimate made when a value is created: the text of a string, the
items of a vector, the entries of a map, the fields of an object, and a fixed
cost. What a value grows afterwards (a vector that gets more items) is not seen
then; the next collection counts the size of everything it leaves.

`env.collect_garbage()` collects at once and also starts the counts again. A game
engine can call it between two frames, when there is time left, so that the
scheduler does not have to collect in the middle of one:

```rust
env.set_garbage_collector_min_values(1_000_000);   // rarely by itself

loop {
    update(&mut env)?;
    draw();
    env.collect_garbage()?;
}
```

It takes a time proportional to everything in the heap, not only to the garbage.

Inside a native function or a hook it is an error, `FireError::InvalidState`, and
nothing is collected: the values the function has just created, for example, are
not referred to by anything yet. `env.mark_and_sweep()` is the same collection
without this check.

A collection keeps what is reachable from the active threads and from
`env.pinned()`. The core pins the globals of a loaded program and what is
registered on a unit, for as long as the environment lives. Anything else that
only the host refers to must be pinned (`env.pinned_mut().insert(ptr)`) before
Fire code runs again: a value created by the host, the function a hook returns,
the result of a previous run, or the function of `load_function_from_source` if
it is not run right away.

## The heap

`env.heap()` is a `FireHeap`, which holds every value:

| Method                       | Gives                                             |
|------------------------------|---------------------------------------------------|
| `len()`, `is_empty()`        | how many values there are                         |
| `get(ptr)`, `get_mut(ptr)`   | the value at `ptr`, or `None`                     |
| `iter()`, `iter_mut()`       | each pointer with its value                       |
| `retain(\|ptr, value\| ...)` | removes the values for which it returns `false`   |

The ones that change it come from `env.heap_mut()` and check nothing: neither
frozen values nor, in `retain`, whether the value is in use. Values are created
with `env.create_heap_value(value)`.

A `FireHeapPtr` is a `u64` in every platform: the position of the value in the
low 32 bits, and in the high ones the generation of that position. The position
of a collected value is used again with another generation, so a pointer kept for
too long finds nothing, never the value that took the place. The numbers say
nothing about the order in which values were created.

The heap keeps the space of the most values it ever had at once.

## In the browser

Fire has no dependencies, except for `wasm32-unknown-unknown`. There
`std::time::Instant` panics, so the scheduler uses the one of the
[`web-time`](https://crates.io/crates/web-time) crate, which needs
`wasm-bindgen`.

`FireInstant` is the type in use, `std::time::Instant` everywhere else. A native
function that makes a thread sleep should use it, to work in both:

```rust
let until = FireInstant::now() + Duration::from_millis(100);
ctx.set_current_thread_state(FireThreadState::Sleeping(until))?;
```

The scheduler does not return while a thread sleeps, so in the browser the page
stops until it wakes.

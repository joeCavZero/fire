//! When the scheduler collects, and what a collection keeps.

use std::time::Duration;

use fire::core::*;

const NEVER: Duration = Duration::from_secs(1_000_000);

/// An environment in which no reason to collect ever applies.
fn quiet() -> (FireEnv, FireUnit) {
    let mut env = FireEnv::new();
    env.set_garbage_collector_interval(NEVER);
    env.set_garbage_collector_min_values(usize::MAX);
    env.set_garbage_collector_min_bytes(usize::MAX);
    let unit = host_functions(&mut env);
    (env, unit)
}

/// A unit with:
/// - `make(n)`: creates `n` values nothing refers to;
/// - `make_strings(n, size)`: the same with strings of `size` bytes;
/// - `grow(v, n)`: adds `n` items to a vector;
/// - `heap_len()`: how many values the heap holds;
/// - `call_back(f)`: calls `f` with `call_function_sync`.
fn host_functions(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();
    unit.register_immutable_native_function(env, "make", |ctx| {
        for _ in 0..int_arg(ctx, 0) {
            ctx.create_box(FireBox::Vector(FireVector::new_empty()));
        }
        Ok(nil())
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "make_strings", |ctx| {
        for _ in 0..int_arg(ctx, 0) {
            let text = "x".repeat(int_arg(ctx, 1));
            ctx.create_box(FireBox::String(text));
        }
        Ok(nil())
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "grow", |ctx| {
        let count = int_arg(ctx, 1);
        match ctx.get_arg_value_mut(0)? {
            FireValue::Box(FireBox::Vector(vector)) => {
                vector.values.extend((0..count).map(|_| nil()));
                Ok(nil())
            }
            _ => Err(FireError::ExpectedVector),
        }
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "heap_len", |ctx| {
        Ok(FireBinded::Mutable(FireCell::Int(
            ctx.env().heap().len() as isize
        )))
    })
    .expect("registered");
    unit.register_immutable_native_function(env, "call_back", |ctx| {
        let callable = ctx.get_arg_cell(0).cloned().expect("a function");
        let thread = ctx.thread();
        let unit = ctx.unit().clone();
        call_function_sync(ctx.env_mut(), thread, &unit, callable, vec![])
    })
    .expect("registered");

    unit
}

fn nil() -> FireBindedCell {
    FireBinded::Mutable(FireCell::Nil)
}

fn int_arg(ctx: &FireNativeFunctionCallContext, index: usize) -> usize {
    match ctx.get_arg_cell(index).map(|cell| cell.value()) {
        Some(FireCell::Int(value)) => *value as usize,
        other => panic!("expected an int, got {:?}", other),
    }
}

fn run(env: &mut FireEnv, unit: &FireUnit, body: &str) -> isize {
    let source = format!("return func() {{ {} }};", body);
    match env.run_function_from_source_using(&source, unit, vec![], 0) {
        Ok(cell) => match cell.value() {
            FireCell::Int(value) => *value,
            other => panic!("expected an int from {:?}, got {:?}", body, other),
        },
        Err(e) => panic!("{:?} failed: {}", body, e),
    }
}

fn vector(env: &mut FireEnv, items: Vec<FireCell>) -> FireHeapPtr {
    let items = items.into_iter().map(FireBinded::Mutable).collect();
    env.create_heap_value(FireValue::Box(FireBox::Vector(FireVector::new(items))))
}

// ---------------------------------------------------------------- marking

#[test]
fn a_long_chain_of_values() {
    let mut env = FireEnv::new();
    let mut last = FireCell::Nil;
    for index in 0..300_000 {
        last = FireCell::Reference(vector(&mut env, vec![FireCell::Int(index), last]));
    }
    let FireCell::Reference(head) = last else {
        panic!("a reference")
    };

    env.pinned_mut().insert(head);
    env.mark_and_sweep();
    assert_eq!(env.heap().len(), 300_000);

    env.pinned_mut().remove(&head);
    env.mark_and_sweep();
    assert_eq!(env.heap().len(), 0);
}

#[test]
fn cycles() {
    let mut env = FireEnv::new();
    let first = vector(&mut env, vec![]);
    let second = vector(&mut env, vec![FireCell::Reference(first)]);
    match env.modify_heap(first) {
        Ok(FireValue::Box(FireBox::Vector(vector))) => {
            vector.push(FireBinded::Mutable(FireCell::Reference(second)));
            vector.push(FireBinded::Mutable(FireCell::Reference(first)));
        }
        other => panic!("expected a vector, got {:?}", other),
    }

    env.pinned_mut().insert(second);
    env.mark_and_sweep();
    assert_eq!(env.heap().len(), 2);

    env.pinned_mut().remove(&second);
    env.mark_and_sweep();
    assert_eq!(env.heap().len(), 0);
}

// ---------------------------------------------------------------- each reason alone

#[test]
fn without_a_reason_nothing_is_collected() {
    let (mut env, unit) = quiet();
    run(
        &mut env,
        &unit,
        "make(5000); make_strings(50, 10000); return 0;",
    );
    assert!(env.heap().len() >= 5050);
}

#[test]
fn collects_by_number_of_values() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_min_values(1000);
    run(
        &mut env,
        &unit,
        "for (var i = 0; i < 20; i++) { make(300); } return 0;",
    );
    assert!(env.heap().len() < 1500, "{}", env.heap().len());
}

#[test]
fn collects_by_bytes() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_min_bytes(1_000_000);
    let peak = run(
        &mut env,
        &unit,
        "var peak = 0;
         for (var i = 0; i < 100; i++) {
             make_strings(10, 20000);
             var len = heap_len();
             if len > peak { peak = len; }
         }
         return peak;",
    );
    // 1000 strings in all; about 50 fit before each collection.
    assert!(peak < 150, "{}", peak);
    assert!(env.heap().len() < 150, "{}", env.heap().len());
}

#[test]
fn collects_by_time() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_interval(Duration::ZERO);
    run(&mut env, &unit, "make(5000); return 0;");
    assert!(env.heap().len() < 100, "{}", env.heap().len());

    let (mut env, unit) = quiet();
    env.set_garbage_collector_interval(Duration::from_millis(5));
    let start = std::time::Instant::now();
    run(
        &mut env,
        &unit,
        "make(5000); for (var i = 0; heap_len() > 1000; i++) { } return 0;",
    );
    assert!(start.elapsed() >= Duration::from_millis(5));
}

#[test]
fn the_default_limits() {
    for (body, collected) in [
        ("make(90000); return 0;", false),
        ("make(110000); return 0;", true),
        ("make_strings(1000, 20000); return 0;", false),
        ("make_strings(1000, 40000); return 0;", true),
    ] {
        let mut env = FireEnv::new();
        let unit = host_functions(&mut env);
        run(&mut env, &unit, body);
        assert_eq!(env.heap().len() < 100, collected, "{}", body);
    }
}

// ---------------------------------------------------------------- what is left counts

#[test]
fn the_limit_grows_with_the_values_that_are_left() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_min_values(100);
    let items = (0..5000)
        .map(|_| FireCell::Reference(vector(&mut env, vec![])))
        .collect();
    let kept = vector(&mut env, items);
    env.pinned_mut().insert(kept);
    env.mark_and_sweep();

    run(&mut env, &unit, "make(3000); return 0;");
    assert!(env.heap().len() > 8000, "{}", env.heap().len());

    run(&mut env, &unit, "make(3000); return 0;");
    assert!(env.heap().len() < 5100, "{}", env.heap().len());
}

#[test]
fn a_collection_by_the_host_starts_the_count_again() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_min_values(1000);
    for _ in 0..900 {
        vector(&mut env, vec![]);
    }
    env.mark_and_sweep();

    run(&mut env, &unit, "make(900); return 0;");
    assert!(env.heap().len() > 900, "{}", env.heap().len());
}

#[test]
fn growth_counts_from_the_next_collection_on() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_min_bytes(100_000);
    let kept = vector(&mut env, vec![]);
    env.pinned_mut().insert(kept);
    env.mark_and_sweep();

    // Growing is not creating: no collection.
    let grow = "return func(v) { make(10); grow(v, 100000); make(10); return 0; };";
    let args = vec![FireBinded::Mutable(FireCell::Reference(kept))];
    env.run_function_from_source_using(grow, &unit, args, 0)
        .expect("grows");
    assert!(env.heap().len() > 20);

    // Afterwards the limit is what is left, more than the 100 KB minimum.
    env.mark_and_sweep();
    run(&mut env, &unit, "make_strings(10, 30000); return 0;");
    assert!(env.heap().len() > 10, "{}", env.heap().len());
    let before = env.heap().len();
    run(&mut env, &unit, "make_strings(100, 30000); return 0;");
    assert!(env.heap().len() < before, "{}", env.heap().len());
}

#[test]
fn nothing_is_collected_inside_call_function_sync() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_min_values(100);
    let inside = run(
        &mut env,
        &unit,
        "return call_back(func() {
             for (var i = 0; i < 10; i++) { make(200); }
             return heap_len();
         });",
    );
    assert!(inside > 2000, "{}", inside);
    // Back in the scheduler, it is.
    assert!(env.heap().len() < 200, "{}", env.heap().len());
}

// ---------------------------------------------------------------- what the host holds

#[test]
fn globals_of_a_program_live_between_runs() {
    let (mut env, unit) = quiet();
    env.set_garbage_collector_interval(Duration::ZERO);
    let program = env
        .load_program_from_source_using(
            "var list = [1, 2];
             func first() { return 1; }
             func second() { return list[1] + third(); }
             func third() { return 3; }",
            &unit,
            0,
        )
        .expect("compiles");

    // Another program runs, and collects, before this one starts.
    run(&mut env, &unit, "make(10); return 0;");
    env.run(program.init().expect("init"), &program)
        .expect("program init");

    // `first` does not refer to anything `second` needs.
    for (name, expected) in [("first", 1), ("second", 5), ("first", 1), ("second", 5)] {
        match env.run_global_function(name, &program, vec![]) {
            Ok(cell) => assert!(
                matches!(cell.value(), FireCell::Int(value) if *value == expected),
                "{:?}",
                cell
            ),
            Err(e) => panic!("{} failed: {}", name, e),
        }
    }
}

#[test]
fn arguments_and_registered_values_are_kept() {
    let (mut env, mut unit) = quiet();
    env.set_garbage_collector_interval(Duration::ZERO);
    let list = FireVector::new(vec![FireBinded::Mutable(FireCell::Int(4))]);
    unit.register_mutable_global(&mut env, "list", FireValue::Box(FireBox::Vector(list)))
        .expect("registered");
    env.run_function_from_source("return func() { return 0; };", vec![], 0)
        .expect("runs without the unit");

    let arg = vector(&mut env, vec![FireCell::Int(5)]);
    let source = "return func(v) { return v[0] * 10 + list[0]; };";
    let args = vec![FireBinded::Mutable(FireCell::Reference(arg))];
    match env.run_function_from_source_using(source, &unit, args, 0) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(54)), "{:?}", cell),
        Err(e) => panic!("failed: {}", e),
    }

    // Only for the run.
    env.mark_and_sweep();
    assert!(env.get_heap(arg).is_none());
}

// ---------------------------------------------------------------- positions of the heap

/// The low 32 bits of a pointer are its position.
fn position(ptr: FireHeapPtr) -> u32 {
    ptr.0 as u32
}

#[test]
fn an_old_pointer_does_not_find_the_value_that_took_its_place() {
    let mut env = FireEnv::new();
    let old = vector(&mut env, vec![FireCell::Int(1)]);
    env.collect_garbage().expect("collects");

    let new = vector(&mut env, vec![FireCell::Int(2)]);
    assert_eq!(position(new), position(old));
    assert_ne!(new, old);
    assert!(env.get_heap(new).is_some());
    assert!(env.get_heap(old).is_none());
    assert!(env.get_heap_mut(old).is_none());
    assert!(matches!(
        env.modify_heap(old),
        Err(FireError::HeapValueNotFound(ptr)) if ptr == old
    ));

    // Pinning the old pointer does not keep the new value.
    env.pinned_mut().insert(old);
    env.collect_garbage().expect("collects");
    assert!(env.heap().is_empty());
}

#[test]
fn millions_of_values_use_the_same_positions() {
    let mut env = FireEnv::new();
    let mut unit = FireUnit::library();
    let highest = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = highest.clone();
    unit.register_immutable_native_function(&mut env, "make", move |ctx| {
        for _ in 0..int_arg(ctx, 0) {
            let ptr = ctx.create_box(FireBox::Vector(FireVector::new_empty()));
            seen.set(seen.get().max(position(ptr)));
        }
        Ok(nil())
    })
    .expect("registered");

    run(
        &mut env,
        &unit,
        "for (var i = 0; i < 3000; i++) { make(1000); } return 0;",
    );
    // Collected at every 100 thousand.
    assert!(highest.get() < 110_000, "{}", highest.get());
}

// ---------------------------------------------------------------- collect_garbage

/// `collect()` calls `collect_garbage`; gives whether it was accepted.
fn collecting_unit(env: &mut FireEnv) -> FireUnit {
    let mut unit = host_functions(env);
    unit.register_immutable_native_function(env, "collect", |ctx| {
        let value = ctx.create_box(FireBox::Vector(FireVector::new_empty()));
        let accepted = ctx.env_mut().collect_garbage().is_ok();
        assert!(ctx.env().get_heap(value).is_some());
        Ok(FireBinded::Mutable(FireCell::Int(accepted as isize)))
    })
    .expect("registered");
    unit
}

#[test]
fn the_host_collects_between_runs() {
    let (mut env, unit) = quiet();
    let kept = vector(&mut env, vec![]);
    env.pinned_mut().insert(kept);
    run(&mut env, &unit, "make(500); return 0;");
    assert!(env.heap().len() > 500);

    env.collect_garbage().expect("collects");
    assert!(env.heap().len() < 100, "{}", env.heap().len());
    assert!(env.get_heap(kept).is_some());
}

#[test]
fn a_native_function_cannot_collect() {
    let mut env = FireEnv::new();
    let unit = collecting_unit(&mut env);
    for body in [
        "return collect();",
        "return call_back(func() { return collect(); });",
        "call_back(func() { return 0; }); return collect();",
    ] {
        assert_eq!(run(&mut env, &unit, body), 0, "{}", body);
    }
    env.collect_garbage().expect("collects after the runs");
}

#[test]
fn a_panic_of_a_native_function_does_not_leave_the_run_open() {
    let mut env = FireEnv::new();
    let mut unit = FireUnit::library();
    unit.register_immutable_native_function(&mut env, "panic", |_| panic!("on purpose"))
        .expect("registered");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(&mut env, &unit, "panic(); return 0;")
    }));
    assert!(result.is_err());
    env.collect_garbage().expect("collects");
}

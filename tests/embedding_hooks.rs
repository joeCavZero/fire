//! The core knows no special method names (`__add`, `__str`, ...): special
//! behaviour comes only from hooks the host registers on the unit.

mod common;

use fire::core::*;
use std::path::Path;

fn rust_sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("readable source directory") {
        let path = entry.expect("directory entry").path();

        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn core_has_no_special_method_names() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_sources(&src, &mut files);
    assert!(!files.is_empty());

    for file in files {
        let text = std::fs::read_to_string(&file).expect("readable source file");

        for (index, line) in text.lines().enumerate() {
            let code = match line.find("//") {
                Some(comment) => &line[..comment],
                None => line,
            };

            assert!(
                !code.contains("\"__"),
                "{}:{} names a special method: {}",
                file.display(),
                index + 1,
                line.trim()
            );
        }
    }
}

/// A host convention, chosen by the test and unknown to the core: `a + b` on
/// objects calls the function stored in `a`'s field `combine`.
fn unit_with_combine_convention(env: &mut FireEnv) -> FireUnit {
    let mut unit = FireUnit::library();
    let combine = env.ensure_pooled_name_ptr("combine".to_string());

    unit.register_custom_add(move |ctx| {
        let field = match ctx.get_arg_value(0) {
            Some(value) => match value.value() {
                FireValue::Box(FireBox::Object(object)) => object.fields.get(&combine).cloned(),
                _ => None,
            },
            None => None,
        };

        match field {
            Some(function) => Ok(function),
            None => Err(FireError::UnsupportedOperation(
                "no 'combine' field".to_string(),
            )),
        }
    })
    .expect("hook registered");

    unit
}

#[test]
fn custom_add_hook_resolves_the_function_to_call() {
    let mut env = FireEnv::new();
    let unit = unit_with_combine_convention(&mut env);

    let source = "return func() {
        type P { var x; var combine; }
        var add = func(a, b) { return a.x + b.x; };
        return P:{x = 1, combine = add} + P:{x = 2, combine = add};
    };";

    match env.run_function_from_source_using(source, &unit, vec![], 0) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(3)), "{:?}", cell),
        Err(e) => panic!("custom add failed: {:?}", e),
    }

    // Without the hook the same code is an error: the core gives no meaning
    // to a field called `combine` (or to any other name).
    let plain = FireUnit::library();
    assert!(
        FireEnv::new()
            .run_function_from_source_using(source, &plain, vec![], 0)
            .is_err()
    );
}

#[test]
fn custom_access_hook_is_found_by_name() {
    let mut env = FireEnv::new();
    let mut unit = FireUnit::library();

    unit.register_custom_access(&mut env, "size", |_ctx| {
        Ok(FireBinded::Mutable(FireCell::Int(7)))
    })
    .expect("hook registered");

    let source = "return func() { type P { var x; } var p = P:{x = 1}; return p.size(); };";

    match env.run_function_from_source_using(source, &unit, vec![], 0) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(7)), "{:?}", cell),
        Err(e) => panic!("custom access failed: {:?}", e),
    }
}

// ---------------------------------------------------------------- access hook on maps

/// Hooks for maps, under names the core does not know:
/// - `total(extra...)`: entries plus extra arguments;
/// - `put(k, v)`: writes an entry, which a frozen map refuses;
/// - `first()`: the value of the first entry;
/// - `len` and `has`: must never win over the native methods.
fn unit_with_map_hooks(env: &mut FireEnv) -> FireUnit {
    let mut unit = common::freeze_unit(env);

    unit.register_custom_access(env, "total", |ctx| {
        let len = match ctx.get_arg_value(0) {
            Some(value) => match value.value() {
                FireValue::Box(FireBox::Map(map)) => map.len(),
                _ => return Err(FireError::ExpectedObject),
            },
            None => return Err(FireError::ExpectedObject),
        };

        Ok(FireBinded::Mutable(FireCell::Int(
            (len + ctx.args_len() - 1) as isize,
        )))
    })
    .expect("hook registered");

    unit.register_custom_access(env, "put", |ctx| {
        let key = match ctx.get_arg_cell(1) {
            Some(cell) => ctx.env().get_value_from_cell(cell.value().clone())?,
            None => return Err(FireError::ExpectedReference),
        };
        let key = FireMapKey::from_value(&key)?;
        let value = ctx.get_arg_cell(2).cloned().expect("value");

        match ctx.get_arg_value_mut(0) {
            Ok(FireValue::Box(FireBox::Map(map))) => {
                map.insert(key, value);
                Ok(FireBinded::Mutable(FireCell::Nil))
            }
            Ok(_) => Err(FireError::ExpectedReference),
            Err(e) => Err(e),
        }
    })
    .expect("hook registered");

    unit.register_custom_access(env, "first", |ctx| match ctx.get_arg_value(0) {
        Some(value) => match value.value() {
            FireValue::Box(FireBox::Map(map)) => {
                let key = map.keys().next().expect("an entry");
                Ok(map.get(key).cloned().expect("its value"))
            }
            _ => Err(FireError::ExpectedReference),
        },
        None => Err(FireError::ExpectedReference),
    })
    .expect("hook registered");

    for name in ["has", "remove", "len", "keys"] {
        unit.register_custom_access(env, name, |_ctx| Ok(FireBinded::Mutable(FireCell::Int(-1))))
            .expect("hook registered");
    }

    unit
}

fn run_with_map_hooks(body: &str) -> Result<FireCell, FireError> {
    let mut env = FireEnv::new();
    let unit = unit_with_map_hooks(&mut env);
    let source = format!("return func() {{ {} }};", body);

    env.run_function_from_source_using(&source, &unit, vec![], 0)
        .map(|cell| cell.value().clone())
}

fn assert_map_int(body: &str, expected: isize) {
    match run_with_map_hooks(body) {
        Ok(FireCell::Int(value)) => assert_eq!(value, expected, "{}", body),
        other => panic!("expected {} from {:?}, got {:?}", expected, body, other),
    }
}

fn assert_map_error(body: &str, needle: &str) {
    match run_with_map_hooks(body) {
        Ok(value) => panic!("expected {:?} to fail, got {:?}", body, value),
        Err(e) => {
            let text = format!("{}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

#[test]
fn custom_access_works_on_maps() {
    assert_map_int(r#"var m = {"a" = 1, "b" = 2}; return m.total();"#, 2);
    assert_map_int(r#"var m = {"a" = 1}; return m.total(0, 0);"#, 3);
    assert_map_int(r#"var m = {}; m.put("a", 5); return m["a"];"#, 5);
    // Read without calling, then called as an ordinary function.
    assert_map_int(r#"var m = {"a" = 1}; var f = m.total; return f(m);"#, 1);
    // An entry with the same name is not an attribute and does not interfere.
    assert_map_int(r#"var m = {"total" = 50}; return m.total();"#, 1);
}

#[test]
fn custom_access_works_on_maps_in_try_calls() {
    assert_map_int(r#"var m = {"a" = 1}; return try m.total() else 0;"#, 1);
    assert_map_int(
        r#"var m = {"a" = 1}; var args = [0, 0]; return try m.total(args...) else 0;"#,
        3,
    );
    assert_map_int(
        r#"const m = {"a" = 1}; try m.put("a", 2) else 9; return m["a"];"#,
        2,
    );
    assert_map_int(
        r#"var m = freeze({"a" = 1}); return (try m.put("a", 2) else 9) + m["a"];"#,
        10,
    );
}

#[test]
fn custom_access_works_on_global_maps() {
    let mut env = FireEnv::new();
    let library = unit_with_map_hooks(&mut env);
    let source = r#"
        var table = {"a" = 1};
        func main() { table.put("b", 2); return table.total() * 10 + table.len(); }
    "#;
    let unit = env
        .load_program_from_source_using(source, &library, 0)
        .expect("program should compile");
    env.run(unit.init().unwrap(), &unit).expect("program init");

    match env.run_global_function("main", &unit, vec![]) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(22)), "{:?}", cell),
        Err(e) => panic!("program failed: {:?}", e),
    }
}

#[test]
fn native_map_methods_win_over_custom_access() {
    assert_map_int(r#"var m = {"a" = 1, "b" = 2}; return m.len();"#, 2);
    assert_map_int(
        r#"var m = {"a" = 1, "b" = 2};
           if m.has("a") & m.remove("a") { return m.keys().len() + m.len(); }
           return 100;"#,
        // `len` on a vector is the hook (-1): only maps have a native `len`.
        0,
    );
}

/// A reference to a reference to a map, which only a host can build, is still
/// a map: native methods first, then hooks.
#[test]
fn map_behind_a_reference_follows_the_same_order() {
    for (method, expected) in [("len", 1), ("missing", 0)] {
        let mut env = FireEnv::new();
        let unit = unit_with_map_hooks(&mut env);
        let mut map = FireMap::new_empty();
        map.insert(
            FireMapKey::from_value(&FireValue::Cell(FireCell::Int(1))).expect("key"),
            FireBinded::Mutable(FireCell::Int(1)),
        );
        let map = env.create_heap_value(FireValue::Box(FireBox::Map(map)));
        let link = env.create_heap_value(FireValue::Cell(FireCell::Reference(map)));
        let source = format!("return func(m) {{ return m.{}(); }};", method);
        let args = vec![FireBinded::Mutable(FireCell::Reference(link))];

        match env.run_function_from_source_using(&source, &unit, args, 0) {
            Ok(cell) => assert!(
                matches!(cell.value(), FireCell::Int(value) if *value == expected),
                "{:?}",
                cell
            ),
            Err(e) => assert!(
                method == "missing"
                    && format!("{}", e).contains("a map has no attribute 'missing'"),
                "{}",
                e
            ),
        }
    }
}

#[test]
fn map_without_method_or_hook_keeps_the_error() {
    let message = "a map has no attribute 'a': entries are read and written with m[key]";

    assert_map_error(r#"var m = {"a" = 1}; return m.a;"#, message);
    assert_map_error(r#"var m = {"a" = 1}; return m.a();"#, message);
    assert_map_error(r#"var m = {"a" = 1}; m.a = 2; return 0;"#, message);
    assert_map_error(r#"var m = {"a" = 1}; m.a += 2; return 0;"#, message);
    // A hook gives a value to read, never a place to write.
    assert_map_error(
        "var m = {}; m.total = 2; return 0;",
        "a map has no attribute 'total'",
    );
}

#[test]
fn custom_access_on_const_maps() {
    for (body, expected) in [
        (r#"const m = {"a" = 1}; return m.total();"#, 1),
        (r#"const m = {"a" = 1}; m.put("a", 2); return m["a"];"#, 2),
        (
            r#"const m = {"a" = 1}; var n = m; n.put("a", 2); return m["a"];"#,
            2,
        ),
        (
            r#"const m = {"in" = {}}; m["in"].put("a", 2); return m["in"]["a"];"#,
            2,
        ),
        (
            r#"const m = {"v" = [1]}; m.first()[0] = 2; return m["v"][0];"#,
            2,
        ),
        (
            r#"var m = {"v" = [1]}; m.first()[0] = 2; return m["v"][0];"#,
            2,
        ),
    ] {
        assert_map_int(body, expected);
    }
    assert_map_error(
        "const m = {}; m.total = 2; return 0;",
        "a map has no attribute 'total'",
    );
}

#[test]
fn custom_access_on_frozen_maps() {
    let map = common::frozen("map");

    assert_map_int(r#"var m = freeze({"a" = 1}); return m.total();"#, 1);
    assert_map_error(
        r#"var m = freeze({"a" = 1}); m.put("a", 2); return 0;"#,
        &map,
    );
    assert_map_error(
        r#"var m = freeze({"a" = 1}); var n = m; n.put("a", 2); return 0;"#,
        &map,
    );
    assert_map_error(
        r#"var m = freeze({"in" = {}}); m["in"].put("a", 2); return 0;"#,
        &map,
    );
    assert_map_error(
        r#"var m = freeze({"v" = [1]}); m.first()[0] = 2; return 0;"#,
        &common::frozen("vector"),
    );
    assert_map_error(
        "var m = freeze({}); m.total = 2; return 0;",
        "a map has no attribute 'total'",
    );
}

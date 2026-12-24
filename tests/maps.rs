//! Native maps: `{key = value}` literals, `m[key]` reads and writes, the
//! methods `has`, `remove`, `len` and `keys`, insertion order, key rules, the
//! opaque `map` type, and objects that only come from a type construction.

mod common;

use fire::core::*;
use fire::lexer::*;
use fire::parser::*;

fn script(source: &str) -> Result<FireAST, FireError> {
    parse_script(lex_source(source.to_string(), 0)?)
}

fn ast_text(source: &str) -> String {
    match script(source) {
        Ok(ast) => format!("{:?}", ast),
        Err(e) => panic!("expected {:?} to parse, got {:?}", source, e),
    }
}

fn assert_parse_error(source: &str, needle: &str) {
    match script(source) {
        Ok(ast) => panic!(
            "expected {:?} to fail with {:?}, got {:?}",
            source, needle, ast
        ),
        Err(e) => {
            let text = format!("{}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

fn run_in(env: &mut FireEnv, body: &str) -> Result<FireCell, FireError> {
    let source = format!("return func() {{ {} }};", body);
    env.run_function_from_source(&source, vec![], 0)
        .map(|cell| cell.value().clone())
}

fn run(body: &str) -> Result<FireCell, FireError> {
    run_in(&mut FireEnv::new(), body)
}

fn run_int(body: &str) -> isize {
    match run(body) {
        Ok(FireCell::Int(value)) => value,
        other => panic!("expected an int from {:?}, got {:?}", body, other),
    }
}

fn run_bool(body: &str) -> bool {
    match run(body) {
        Ok(FireCell::Bool(value)) => value,
        other => panic!("expected a bool from {:?}, got {:?}", body, other),
    }
}

fn assert_runtime_error(body: &str, needle: &str) {
    match run(body) {
        Ok(value) => panic!(
            "expected {:?} to fail with {:?}, got {:?}",
            body, needle, value
        ),
        Err(e) => {
            let text = format!("{}", e);
            assert!(text.contains(needle), "expected {:?} in {}", needle, text);
        }
    }
}

// ---------------------------------------------------------------- parsing

#[test]
fn brace_is_always_a_map_literal() {
    let empty = ast_text("var m = {};");
    assert!(empty.contains("Map([])"), "{}", empty);

    let text = ast_text(r#"var m = {"a" = 1, "b" = 2};"#);
    assert!(text.contains("Map(["), "{}", text);
    assert!(!text.contains("ObjectConstruction"), "{}", text);
}

#[test]
fn map_keys_are_expressions() {
    // `{k = 1}` uses the value of the variable `k`, not the text "k".
    let text = ast_text("var m = {k = 1};");
    assert!(
        text.contains("key: FirePositioned { value: Identifier"),
        "{}",
        text
    );

    let text = ast_text(r#"var m = {"a" .. "b" = 1, 1 + 1 = 2};"#);
    assert!(text.contains("Concat"), "{}", text);
    assert!(text.contains("Add"), "{}", text);
}

#[test]
fn objects_come_only_from_type_construction() {
    let text = ast_text("var p = Point:{x = 1, y = 2};");
    assert!(text.contains("ObjectConstruction"), "{}", text);

    let text = ast_text("var p = geo:Point:{x = 1};");
    assert!(text.contains("ObjectConstruction"), "{}", text);
    assert!(text.contains("MemberAccess"), "{}", text);
}

#[test]
fn map_literal_syntax_errors() {
    assert_parse_error(
        "var m = {1 2};",
        "expected '=' after a map key: found number '2'; write entries as {key = value}",
    );
    assert_parse_error(
        "var m = {1 = 2 3 = 4};",
        "expected ',' or '}' after a map entry",
    );
    assert_parse_error("var m = {1 = 2", "expected '}' to close the map literal");
}

#[test]
fn map_type_hint() {
    let text = ast_text(r#"var m: map[string -> int] = {"a" = 1};"#);
    assert!(text.contains("type_hint: Some"), "{}", text);
    assert!(text.contains("Map("), "{}", text);

    ast_text("var m: map = {};");
    ast_text("var m: map[int|string -> int|f32] = {};");
    ast_text("var m: map[string -> vec[int]] = {};");
    ast_text("var f = func(m: map[string -> int]) -> map[bool -> string] { return {}; };");

    assert_parse_error(
        "var m: map(string, int) = {};",
        "'map(K, V)' is not used: a type hint writes 'map[K -> V]'",
    );
    assert_parse_error(
        "var m: map[string, int] = {};",
        "expected '->' between the key and value types of 'map[K -> V]'",
    );
    assert_parse_error(
        "var m: map[string -> int = {};",
        "expected ']' to close 'map[K -> V]'",
    );
}

// ---------------------------------------------------------------- reading and writing

#[test]
fn read_and_write_with_index() {
    assert_eq!(
        run_int(r#"var m = {"a" = 1, "b" = 2}; return m["a"] * 10 + m["b"];"#),
        12
    );
    assert_eq!(
        run_int(r#"var m = {}; m["x"] = 5; m["x"] += 1; m["x"]++; return m["x"];"#),
        7
    );
    assert_eq!(
        run_int(r#"var m = {"a" = 1}; m["a"], m["b"] = 10, 20; return m["a"] + m["b"];"#),
        30
    );
}

#[test]
fn key_is_the_value_of_the_expression() {
    assert_eq!(
        run_int(r#"var k = "z"; var m = {k = 3}; return m["z"];"#),
        3
    );
    assert_eq!(run_int(r#"var m = {"a" .. "b" = 4}; return m["ab"];"#), 4);
    assert_eq!(run_int("var m = {1 + 1 = 5}; return m[2];"), 5);
    // An undefined variable as a key is an error, never the text "k".
    assert!(run("var m = {k = 1}; return 0;").is_err());
}

#[test]
fn missing_key_is_an_error() {
    assert_runtime_error(
        r#"var m = {"a" = 1}; return m["b"];"#,
        "KeyNotFound(\"the map has no key \\\"b\\\": check with 'm.has(key)' before reading\")",
    );
    assert_runtime_error(r#"var m = {}; m["x"] += 1; return 0;"#, "KeyNotFound");
}

#[test]
fn key_types() {
    assert_eq!(
        run_int(
            r#"var m = {1 = 1, 1u = 2, 1b = 3, true = 4, "1" = 5};
               return m[1] + m[1u] * 10 + m[1b] * 100 + m[true] * 1000 + m["1"] * 10000;"#
        ),
        54321
    );
    // No implicit conversion: int 1 and uint 1 are different keys.
    assert_runtime_error("var m = {1 = 1}; return m[1u];", "the map has no key 1u");
}

#[test]
fn invalid_keys_are_errors() {
    for (body, kind) in [
        ("var m = {1.5 = 1}; return 0;", "not f32"),
        ("var m = {(1.5 as f64) = 1}; return 0;", "not f64"),
        ("var m = {nil = 1}; return 0;", "not nil"),
        ("var m = {[1] = 1}; return 0;", "not vector"),
        ("var m = {{} = 1}; return 0;", "not map"),
        ("var m = {}; m[1.5] = 1; return 0;", "not f32"),
        ("var m = {}; return m[nil];", "not nil"),
        (r#"var m = {"a" = 1}; return m.has(1.5);"#, "not f32"),
    ] {
        assert_runtime_error(
            body,
            &format!("map keys must be int, uint, byte, bool or string, {}", kind),
        );
    }
}

#[test]
fn duplicate_literal_keys_are_an_error() {
    assert_runtime_error(
        r#"var m = {"a" = 1, "a" = 2}; return 0;"#,
        "the key \\\"a\\\" appears twice in a map literal",
    );
    assert_runtime_error(
        r#"var k = "a"; var m = {k = 1, "a" = 2}; return 0;"#,
        "twice",
    );
}

// ---------------------------------------------------------------- methods

#[test]
fn has_remove_len() {
    assert!(run_bool(r#"var m = {"a" = 1}; return m.has("a");"#));
    assert!(!run_bool(r#"var m = {"a" = 1}; return m.has("b");"#));
    assert_eq!(run_int(r#"var m = {"a" = 1, "b" = 2}; return m.len();"#), 2);
    assert_eq!(run_int("var m = {}; return m.len();"), 0);
    assert_eq!(
        run_int(
            r#"var m = {"a" = 1, "b" = 2};
               var removed = m.remove("a");
               var again = m.remove("a");
               if removed & !again & !m.has("a") { return m.len(); }
               return -1;"#
        ),
        1
    );
}

#[test]
fn keys_follow_insertion_order() {
    let body = r#"
        var m = {"c" = 1, "a" = 2};
        m["b"] = 3;
        m["c"] = 10;         // overwriting keeps the position
        m.remove("a");
        m["a"] = 4;          // removed and inserted again: goes to the end
        var k = m.keys();
        return k[0] .. k[1] .. k[2] == "cba";
    "#;
    assert!(run_bool(body));

    assert!(run_bool(
        r#"var m = {3 = "x", 1 = "y", 2 = "z"}; var k = m.keys(); return k[0] == 3 & k[1] == 1 & k[2] == 2;"#
    ));
}

#[test]
fn dot_on_a_map_only_reaches_methods() {
    assert_runtime_error(
        r#"var m = {"a" = 1}; return m.a;"#,
        "a map has no attribute 'a': entries are read and written with m[key]",
    );
    assert_runtime_error(
        r#"var m = {}; m.a = 1; return 0;"#,
        "a map has no attribute 'a'",
    );
    assert_runtime_error(
        r#"var m = {"len" = 1}; return m.size();"#,
        "a map has no attribute 'size'",
    );
    assert_runtime_error(
        r#"var m = {}; return m.has();"#,
        "the map method 'has' takes 1 argument, found 0",
    );
    assert_runtime_error(
        r#"var m = {}; return m.len(1);"#,
        "the map method 'len' takes 0 arguments, found 1",
    );
}

#[test]
fn methods_work_on_maps_passed_around() {
    let body = r#"
        var count = func(m, key) {
            if m.has(key) { m[key] += 1; } else { m[key] = 1; }
        };
        var m = {};
        var words = ["a", "b", "a", "c", "a"];
        for (var i = 0; i < 5; i++) { count(m, words[i]); }
        return m["a"] * 100 + m["b"] * 10 + m.len();
    "#;
    assert_eq!(run_int(body), 313);
}

// ---------------------------------------------------------------- const

#[test]
fn const_maps_only_protect_the_name() {
    assert_runtime_error("const m = {}; m = {}; return 0;", "it is declared const");
    for (write, expected) in [
        (r#"m["a"] = 2; return m["a"];"#, 2),
        (r#"m["b"] = 2; return m.len();"#, 3),
        (r#"m.remove("a"); return m.len();"#, 1),
        (r#"m["v"][0] = 2; return m["v"][0];"#, 2),
    ] {
        let body = format!(r#"const m = {{"a" = 1, "v" = [1]}}; {}"#, write);
        assert_eq!(run_int(&body), expected, "{}", body);
    }
    assert_eq!(
        run_int(r#"const m = {"a" = 1}; return m["a"] + m.len();"#),
        2
    );
    assert!(run_bool(r#"const m = {"a" = 1}; return m.has("a");"#));
}

#[test]
fn frozen_maps_are_deeply_constant() {
    for (write, kind) in [
        (r#"m["a"] = 2;"#, "map"),
        (r#"m["b"] = 2;"#, "map"),
        (r#"m.remove("a");"#, "map"),
        (r#"m["v"][0] = 2;"#, "vector"),
    ] {
        common::assert_frozen(
            &format!(
                r#"var m = freeze({{"a" = 1, "v" = [1]}}); {} return 0;"#,
                write
            ),
            kind,
        );
    }
    common::assert_int(r#"var m = freeze({"a" = 1}); return m["a"] + m.len();"#, 2);
}

// ---------------------------------------------------------------- objects

#[test]
fn objects_only_use_dot() {
    let point = "type Point { var x: int; var y: int; } var p = Point:{x = 1, y = 2};";
    assert_eq!(run_int(&format!("{} p.x = 5; return p.x + p.y;", point)), 7);
    assert_runtime_error(
        &format!(r#"{} return p["x"];"#, point),
        "objects are not indexable: read and write fields with '.' (o.x)",
    );
    assert_runtime_error(
        &format!(r#"{} p["x"] = 3; return 0;"#, point),
        "objects are not indexable",
    );
}

// ---------------------------------------------------------------- types

#[test]
fn map_type_is_opaque() {
    // `as map` only checks the kind and returns the very same map.
    assert_eq!(
        run_int(r#"var m = {"a" = 1}; var n = m as map; n["b"] = 2; return m.len();"#),
        2
    );
    assert_eq!(run_int("var n = {} as map; return n.len();"), 0);
    assert_eq!(
        run_int(r#"var n = {"a" = true, 1 = "x"} as map; return n.len();"#),
        2
    );
    assert_runtime_error("var n = [1] as map; return 0;", "InvalidConversion");
    assert_runtime_error(r#"var n = "a" as map; return 0;"#, "InvalidConversion");
    // The same map, whatever the name is declared as, frozen or not.
    assert_eq!(
        run_int(r#"const m = {"a" = 1}; var n = m as map; n["a"] = 2; return m["a"];"#),
        2
    );
    common::assert_frozen(
        r#"const m = freeze({"a" = 1}); var n = m as map; n["a"] = 2; return 0;"#,
        "map",
    );
}

#[test]
fn map_item_types_are_only_written_in_hints() {
    assert_parse_error(
        "var n = {} as map(string, int);",
        "'map(K, V)' is not a type: 'as' and is/impls use plain 'map'",
    );
    assert_parse_error(
        "var n = {} as map[string -> int];",
        "'map[K -> V]' is only written in type hints",
    );
    assert_parse_error(
        "var t = map[string -> int];",
        "'map[K -> V]' is only written in type hints",
    );
}

#[test]
fn maps_are_references() {
    // Like vectors and objects, maps are compared by identity (a host hook can
    // provide another equality); variables share the same map.
    assert!(!run_bool("return {1 = 1} == {1 = 1};"));
    assert!(run_bool("var m = {1 = 1}; var n = m; return m == n;"));
    assert!(run_bool(
        "var m = {}; var n = m; n[1] = 1; return m.has(1);"
    ));
}

// ---------------------------------------------------------------- garbage collector

#[test]
fn garbage_collector_traces_map_entries() {
    let mut env = FireEnv::new();
    env.set_garbage_collector_interval(std::time::Duration::ZERO);

    let body = r#"
        var m = {};
        for (var i = 0; i < 50; i++) {
            m[i] = {"name" = "n" .. (i as string), "items" = [i, i + 1]};
        }
        var total = 0;
        var keys = m.keys();
        for (var i = 0; i < 50; i++) {
            var entry = m[keys[i]];
            if entry["name"] == "n" .. (i as string) { total += entry["items"][1]; }
        }
        return total;
    "#;

    match run_in(&mut env, body) {
        Ok(FireCell::Int(value)) => assert_eq!(value, (1..=50).sum::<isize>()),
        other => panic!("expected the sum, got {:?}", other),
    }
}

#[test]
fn maps_in_program_mode() {
    let source = r#"
        var table = {"one" = 1, "two" = 2};

        func lookup(name) {
            if table.has(name) { return table[name]; }
            return 0;
        }

        func main() {
            table["three"] = 3;
            return lookup("one") + lookup("three") * 10 + lookup("four") * 100;
        }
    "#;

    let mut env = FireEnv::new();
    let unit = env
        .load_program_from_source(source, 0)
        .expect("program should compile");
    env.run(unit.init().unwrap(), &unit).expect("program init");

    match env.run_global_function("main", &unit, vec![]) {
        Ok(cell) => assert!(matches!(cell.value(), FireCell::Int(31)), "{:?}", cell),
        Err(e) => panic!("program failed: {:?}", e),
    }
}

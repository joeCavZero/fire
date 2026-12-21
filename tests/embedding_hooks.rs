//! The core knows no special method names (`__add`, `__str`, ...): special
//! behaviour comes only from hooks the host registers on the unit.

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

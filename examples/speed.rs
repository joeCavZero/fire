//! Measures a small script called on many objects at every step of a game:
//! `cargo run --release --example speed`

use std::collections::HashMap;
use std::time::Instant;

use fire::prelude::*;

const OBJECTS: usize = 1000;
const STEPS: usize = 300;

const PROGRAM: &str = r#"
type Node {
    var position = vec3(0.0, 0.0, 0.0);
    var direction = vec3(1.0, 0.0, 0.5);
    var speed = 5.0;
}

func create() {
    return Node:{};
}

func update(node, dt) {
    node.position = node.position + node.direction * (node.speed * dt);
}
"#;

/// The names of the fields of a vec3.
#[derive(Clone, Copy)]
struct Names([FireNamePoolPtr; 3]);

impl Names {
    fn create(self, env: &mut FireEnv, numbers: [f32; 3]) -> Result<FireBindedCell, FireError> {
        let fields: HashMap<_, _> = self
            .0
            .into_iter()
            .zip(numbers.map(|number| FireBinded::Mutable(FireCell::Float32(number))))
            .collect();
        let object = FireBox::Object(FireObject::new(fields));
        let cell = FireCell::Reference(env.create_heap_value(FireValue::Box(object)));
        env.freeze(&cell)?;
        Ok(FireBinded::Mutable(cell))
    }

    fn read(self, env: &FireEnv, cell: &FireCell) -> Result<[f32; 3], FireError> {
        let object = match env.resolve_cell(cell) {
            FireCell::Reference(ptr) => match env.get_heap(ptr) {
                Some(FireValue::Box(FireBox::Object(object))) => object,
                _ => return Err(FireError::ExpectedObject),
            },
            _ => return Err(FireError::ExpectedObject),
        };

        let mut numbers = [0.0; 3];
        for (number, name) in numbers.iter_mut().zip(self.0) {
            *number = float(object.fields.get(&name))?;
        }
        Ok(numbers)
    }
}

fn float(cell: Option<&FireBindedCell>) -> Result<f32, FireError> {
    match cell.map(|cell| cell.value()) {
        Some(FireCell::Float32(number)) => Ok(*number),
        _ => Err(FireError::ExpectedNumber),
    }
}

/// The operands of `+` or `*`.
fn operands(
    ctx: &FireNativeFunctionCallContext,
) -> Result<(FireBindedCell, FireBindedCell), FireError> {
    match (ctx.get_arg_cell(0), ctx.get_arg_cell(1)) {
        (Some(left), Some(right)) => Ok((left.clone(), right.clone())),
        _ => Err(FireError::ExpectedValue),
    }
}

/// Creates a function an operator hook can give, pinned because only the hook
/// refers to it.
fn pinned_function<F>(env: &mut FireEnv, function: F) -> FireBindedCell
where
    F: Fn(&mut FireNativeFunctionCallContext) -> Result<FireBindedCell, FireError> + 'static,
{
    let function = FireFunction::new_native(function);
    let ptr = env.create_heap_value(FireValue::Box(FireBox::Function(function)));
    env.pinned_mut().insert(ptr);
    FireBinded::Mutable(FireCell::Reference(ptr))
}

/// `vec3(x, y, z)`, `vec3 + vec3` and `vec3 * number`.
fn vec3_library(env: &mut FireEnv) -> Result<FireUnit, FireError> {
    let names = Names(["x", "y", "z"].map(|name| env.ensure_pooled_name_ptr(name.to_string())));
    let mut library = FireUnit::library();

    library.register_immutable_native_function(env, "vec3", move |ctx| {
        let numbers = [
            float(ctx.get_arg_cell(0))?,
            float(ctx.get_arg_cell(1))?,
            float(ctx.get_arg_cell(2))?,
        ];
        names.create(ctx.env_mut(), numbers)
    })?;

    let add = pinned_function(env, move |ctx| {
        let (left, right) = operands(ctx)?;
        let left = names.read(ctx.env(), left.value())?;
        let right = names.read(ctx.env(), right.value())?;
        let sum = [left[0] + right[0], left[1] + right[1], left[2] + right[2]];
        names.create(ctx.env_mut(), sum)
    });
    library.register_custom_add(move |_| Ok(add.clone()))?;

    let multiply = pinned_function(env, move |ctx| {
        let (left, right) = operands(ctx)?;
        let left = names.read(ctx.env(), left.value())?;
        let right = float(Some(&right))?;
        names.create(ctx.env_mut(), left.map(|number| number * right))
    });
    library.register_custom_multiply(move |_| Ok(multiply.clone()))?;

    Ok(library)
}

fn main() -> Result<(), FireError> {
    let mut env = FireEnv::new();
    let library = vec3_library(&mut env)?;
    let unit = env.load_program_from_source_using(PROGRAM, &library, 0)?;
    if let Some(init) = unit.init() {
        env.run(init, &unit)?;
    }

    let mut objects = Vec::new();
    for _ in 0..OBJECTS {
        let object = env.run_global_function("create", &unit, vec![])?;
        if let FireCell::Reference(ptr) = object.value() {
            env.pinned_mut().insert(*ptr);
        }
        objects.push(object);
    }

    let mut times = Vec::new();
    for _ in 0..STEPS {
        let start = Instant::now();
        for object in &objects {
            let dt = FireBinded::Mutable(FireCell::Float32(0.016));
            env.run_global_function("update", &unit, vec![object.clone(), dt])?;
        }
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    let mean = times.iter().sum::<f64>() / times.len() as f64;
    times.sort_by(f64::total_cmp);
    println!(
        "{OBJECTS} objects, {STEPS} steps: mean {mean:.2} ms, median {:.2} ms, worst {:.2} ms",
        times[STEPS / 2],
        times[STEPS - 1]
    );
    Ok(())
}

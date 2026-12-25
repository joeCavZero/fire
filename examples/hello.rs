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

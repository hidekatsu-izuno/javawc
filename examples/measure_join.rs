//! Measure both sides of a WasmGC call. See tests/measure-builder-runtime.sh.
use std::{env, path::Path};
use wasmtime::{Collector, Config, Engine, Linker, Module, Result, Store};

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let base = Path::new(&args[0]);
    let mut config = Config::new();
    config
        .wasm_gc(true)
        .wasm_exceptions(true)
        .collector(Collector::Copying);
    let engine = Engine::new(&config)?;
    for variant in 0..=1 {
        let load = |name: &str| -> Result<Module> {
            let bytes = std::fs::read(base.join(format!("{name}{variant}.wasm")))?;
            let module = Module::from_binary(&engine, &bytes)?;
            println!(
                "{variant} {name} Wasm={} AOT={}",
                bytes.len(),
                module.serialize()?.len()
            );
            Ok(module)
        };
        let pool = load("pool")?;
        let app = load("guest")?;
        let mut store = Store::new(&engine, ());
        let mut linker = Linker::new(&engine);
        // This entry point has no class loader queries. Only registration
        // is omitted, identically in both variants.
        for import in app.imports().filter(|i| i.module() != "pool") {
            assert_eq!(import.module(), "javawc:archive-runtime");
            assert_eq!(import.name(), "register-loader-package-name");
            linker.func_new(
                import.module(),
                import.name(),
                import.ty().unwrap_func().clone(),
                |_, _, _| Ok(()),
            )?;
        }
        let runtime = linker.instantiate(&mut store, &pool)?;
        linker.instance(&mut store, "pool", runtime)?;
        for _ in 0..2 {
            let guest = linker.instantiate(&mut store, &app)?;
            let run = guest.get_typed_func::<i32, i32>(&mut store, "Pairs.run")?;
            for line in std::fs::read_to_string(base.join("expected"))?.lines() {
                let (n, value) = line.split_once(' ').unwrap();
                assert_eq!(run.call(&mut store, n.parse()?)?, value.parse::<i32>()?);
            }
        }
        println!("PASS variant {variant}");
    }
    Ok(())
}

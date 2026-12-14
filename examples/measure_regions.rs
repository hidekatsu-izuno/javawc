//! Compare two return strategies across an actual Wasm module boundary.
//! Run with tests/measure-regions.sh. These fixed-size pools are test fixtures.
use std::{env, time::Instant};
use wasmtime::{Engine, Linker, Module, Result, Store};

const ROUNDS: i32 = 128;

fn expected(early: bool) -> i32 {
    let mut sum = 0;
    for n in 1..=ROUNDS {
        let mut values = std::array::from_fn::<_, 64, _>(|i| n + i as i32 * 4);
        if early {
            for i in (0..64).step_by(2) {
                sum += values[i];
                values[i] = n - i as i32 * 4;
            }
        }
        sum += values.iter().sum::<i32>();
    }
    sum
}

fn main() -> Result<()> {
    let mut paths = env::args_os().skip(1);
    let engine = Engine::default();
    let pool = Module::from_file(&engine, paths.next().expect("runtime.wasm"))?;
    let app = Module::from_file(&engine, paths.next().expect("workload.wasm"))?;
    println!("size early individual peak_bytes pages ns_per_round");
    for size in [64, 8192] {
        for early in [false, true] {
            let want = expected(early);
            let mut samples = [Vec::new(), Vec::new()];
            for pass in 0..9 {
                for index in 0..2 {
                    let mode = (index + pass) % 2;
                    let mut store = Store::new(&engine, ());
                    let mut linker = Linker::new(&engine);
                    let runtime = linker.instantiate(&mut store, &pool)?;
                    linker.instance(&mut store, "pool", runtime)?;
                    let guest = linker.instantiate(&mut store, &app)?;
                    let run =
                        guest.get_typed_func::<(i32, i32, i32, i32), i32>(&mut store, "run")?;
                    let args = (size, mode as i32, i32::from(early), ROUNDS);
                    assert_eq!(run.call(&mut store, args)?, want);
                    let start = Instant::now();
                    let sum = run.call(&mut store, args)?;
                    let ns = start.elapsed().as_nanos();
                    assert_eq!(sum, want);
                    let high = runtime
                        .get_global(&mut store, "high")
                        .unwrap()
                        .get(&mut store)
                        .unwrap_i32()
                        - 256;
                    let pages = runtime
                        .get_memory(&mut store, "memory")
                        .unwrap()
                        .size(&store);
                    let count = if mode == 0 && early { 96 } else { 64 };
                    assert_eq!(high, size * count);
                    assert_eq!(pages, (high as u64 + 256).div_ceil(65536));
                    samples[mode].push(ns);
                    if pass == 8 {
                        samples[mode].sort_unstable();
                        println!(
                            "{size} {early} {mode} {high} {pages} {}",
                            samples[mode][4] / ROUNDS as u128
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

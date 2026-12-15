//! JSR 223 core modules run in independent, fuel-metered stores. The outer
//! application's Linker, WASI context and host functions never enter them.
use super::http::{GuestArray, char_array, string, units};
use javawc::wasm::archive_runtime::{Import, MODULE};
use std::sync::{Mutex, OnceLock};
use wasmtime::{
    Caller, Config, Engine, Extern, ExternRef, ExternType, Global, Instance, Linker, Module,
    Mutability, Result, Rooted, Store, StoreLimits, StoreLimitsBuilder, Val, ValType, bail, ensure,
    error::Context,
};

const SOURCE_LIMIT: usize = 1024 * 1024;
const MEMORY_LIMIT: usize = 16 * 1024 * 1024;
const FUEL: u64 = 10_000_000;
const MAX_ARGS: usize = 256;
type Handle = Rooted<ExternRef>;
type Outcome = (Option<Handle>, i32, Option<GuestArray>);

struct Program {
    module: Module,
    names: Vec<String>,
}
struct Session {
    store: Store<StoreLimits>,
    instance: Instance,
}

// Do not enable fuel instrumentation on ordinary AOT Java code.
fn engine() -> Result<&'static Engine> {
    static ENGINE: OnceLock<Result<Engine>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let mut config = Config::new();
            config
                .consume_fuel(true)
                .wasm_gc(false)
                .memory_reservation(MEMORY_LIMIT as u64);
            Engine::new(&config)
        })
        .as_ref()
        .map_err(|e| wasmtime::format_err!("{e:#}"))
}

fn numeric(ty: &ValType) -> bool {
    matches!(
        ty,
        ValType::I32 | ValType::I64 | ValType::F32 | ValType::F64
    )
}

impl Program {
    fn compile(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= SOURCE_LIMIT, "module exceeds 1 MiB");
        let module = Module::from_binary(engine()?, bytes).context("Wasm validation")?;
        let mut names = Vec::new();
        for import in module.imports() {
            ensure!(names.len() < MAX_ARGS, "too many imports");
            ensure!(
                import.module() == "bindings"
                    && !import.name().is_empty()
                    && matches!(import.ty(), ExternType::Global(g) if g.mutability() == Mutability::Const && numeric(g.content())),
                "Wasm link: denied import {}.{}",
                import.module(),
                import.name()
            );
            names.push(import.name().to_owned());
        }
        Ok(Self { module, names })
    }

    fn instantiate(&self, args: &[Val]) -> Result<Session> {
        ensure!(args.len() == self.names.len(), "wrong number of bindings");
        let limits = StoreLimitsBuilder::new()
            .memory_size(MEMORY_LIMIT)
            .memories(1)
            .instances(1)
            .tables(1)
            .table_elements(16384)
            .build();
        let mut store = Store::new(self.module.engine(), limits);
        store.limiter(|limits| limits);
        store.set_fuel(FUEL)?;
        let mut imports = Vec::with_capacity(args.len());
        for (import, value) in self.module.imports().zip(args) {
            let ExternType::Global(ty) = import.ty() else {
                bail!("invalid import")
            };
            let global = Global::new(&mut store, ty, *value)
                .with_context(|| format!("Wasm link: binding {}", import.name()))?;
            imports.push(Extern::Global(global));
        }
        let instance =
            Instance::new(&mut store, &self.module, &imports).context("Wasm instantiation")?;
        Ok(Session { store, instance })
    }
}

impl Session {
    fn invoke(&mut self, name: &str, args: &[Val]) -> Result<Option<Vec<Val>>> {
        let Some(function) = self.instance.get_func(&mut self.store, name) else {
            return Ok(None);
        };
        let ty = function.ty(&self.store);
        ensure!(
            ty.params().all(|ty| numeric(&ty)) && ty.results().all(|ty| numeric(&ty)),
            "only numeric Wasm signatures are supported"
        );
        let mut values = vec![Val::I32(0); ty.results().len()];
        // The budget belongs to the instance, including start and all later calls.
        function
            .call(&mut self.store, args, &mut values)
            .with_context(|| format!("Wasm invocation: {name}"))?;
        Ok(Some(values))
    }
}

fn argument(pair: &[i64]) -> Result<Val> {
    Ok(match pair[0] {
        1 => Val::I32(pair[1] as i32),
        2 => Val::I64(pair[1]),
        3 => Val::F32(pair[1] as u32),
        4 => Val::F64(pair[1] as u64),
        _ => bail!("expected Integer, Long, Float or Double"),
    })
}

fn data<'a, T, V: 'static>(caller: &'a Caller<'_, T>, handle: &'a Option<Handle>) -> Result<&'a V> {
    handle
        .as_ref()
        .context("no active module")?
        .data(caller)?
        .and_then(|x| x.downcast_ref::<V>())
        .context("invalid script handle")
}

fn outcome<T, V: Send + Sync + 'static>(
    caller: &mut Caller<'_, T>,
    template: &GuestArray,
    result: Result<Option<(V, i32)>>,
) -> Result<Outcome> {
    match result {
        Ok(Some((state, count))) => Ok((Some(ExternRef::new(caller, state)?), count, None)),
        Ok(None) => Ok((None, -1, None)),
        Err(e) => Ok((
            None,
            0,
            Some(char_array(
                caller,
                template,
                format!("{e:#}").encode_utf16(),
            )?),
        )),
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ScriptCompile.name(),
        |mut caller: Caller<'_, T>, source: GuestArray, binary: i32, template: GuestArray| {
            let result = (|| {
                let len = source.len(&caller)? as usize;
                ensure!(len <= SOURCE_LIMIT, "source exceeds 1 MiB");
                let bytes = if binary != 0 {
                    let mut bytes = vec![0u8; len];
                    source.copy_i8_range_to_slice(&mut caller, 0, &mut bytes)?;
                    bytes
                } else {
                    let text = String::from_utf16(&units(&mut caller, &source)?)
                        .context("invalid WAT string")?;
                    ensure!(text.len() <= SOURCE_LIMIT, "source exceeds 1 MiB");
                    wat::parse_str(text).context("WAT parse")?
                };
                let program = Program::compile(&bytes)?;
                let count = program.names.len() as i32;
                Ok(Some((program, count)))
            })();
            outcome(&mut caller, &template, result)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ScriptBinding.name(),
        |mut caller: Caller<'_, T>, handle: Option<Handle>, index: i32, template: GuestArray| {
            let key = data::<_, Program>(&caller, &handle)?
                .names
                .get(index as usize)
                .context("missing binding")?
                .clone();
            char_array(&mut caller, &template, key.encode_utf16())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ScriptExecute.name(),
        |mut caller: Caller<'_, T>,
         handle: Option<Handle>,
         name: Option<GuestArray>,
         input: GuestArray,
         template: GuestArray| {
            let args = (|| -> Result<Vec<Val>> {
                let count = input.len(&caller)? as usize;
                ensure!(
                    count <= MAX_ARGS * 2 && count % 2 == 0,
                    "invalid argument count"
                );
                let mut raw = vec![0; count];
                input.copy_i64_range_to_slice(&mut caller, 0, &mut raw)?;
                raw.chunks_exact(2).map(argument).collect()
            })();
            if let Some(name) = name {
                let result = (|| {
                    let name = string(&mut caller, &name)?;
                    let session = data::<_, Mutex<Session>>(&caller, &handle)?;
                    let mut session = session
                        .lock()
                        .map_err(|_| wasmtime::format_err!("script lock failed"))?;
                    Ok(session.invoke(&name, &args?)?.map(|values| {
                        let count = values.len() as i32;
                        (values, count)
                    }))
                })();
                outcome(&mut caller, &template, result)
            } else {
                let result = (|| {
                    let program = data::<_, Program>(&caller, &handle)?;
                    Ok(Some((Mutex::new(program.instantiate(&args?)?), 0)))
                })();
                outcome(&mut caller, &template, result)
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ScriptResult.name(),
        |caller: Caller<'_, T>, handle: Option<Handle>, index: i32| -> Result<(i32, i64)> {
            let values = data::<_, Vec<Val>>(&caller, &handle)?;
            Ok(
                match values
                    .get(index as usize)
                    .context("missing script result")?
                {
                    Val::I32(x) => (1, *x as i64),
                    Val::I64(x) => (2, *x),
                    Val::F32(x) => (3, *x as i64),
                    Val::F64(x) => (4, *x as i64),
                    _ => bail!("non-numeric script result"),
                },
            )
        },
    )?;
    Ok(())
}

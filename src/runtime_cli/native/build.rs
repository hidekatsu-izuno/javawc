use super::*;
use anyhow::{Context, Result, ensure};
use std::{collections::HashSet, fs, io::Write, path::Path, process::Command};
use wasmtime::{Engine, Store};

// Preserve only the records used by the Java host. Executable sections and
// passive Wasm data are already present in the serialized Wasmtime module.
fn metadata(wasm: &[u8]) -> Result<Vec<u8>> {
    use javawc::wasm::{THREAD_SCHEDULER_MARKER, uses_thread_scheduler};
    let mut records = wasm_encoder::Module::new();
    let mut scheduler_marker = false;
    for payload in wasmparser::Parser::new(0).parse_all(wasm) {
        if let wasmparser::Payload::CustomSection(section) = payload? {
            scheduler_marker |= section.name() == THREAD_SCHEDULER_MARKER;
            records.section(&wasm_encoder::CustomSection {
                name: section.name().into(),
                data: section.data().into(),
            });
        }
    }
    // The host sees only custom sections. Preserve the engine requirement
    // inferred from class dispatch imports before dropping the import table.
    if !scheduler_marker && uses_thread_scheduler(wasm) {
        records.section(&wasm_encoder::CustomSection {
            name: THREAD_SCHEDULER_MARKER.into(),
            data: (&[][..]).into(),
        });
    }
    Ok(records.finish())
}

fn needs_command_host(system: bool, imports: &HashSet<(&str, &str)>) -> bool {
    system
        || [Import::SystemInputRead, Import::NioSocketInherited]
            .iter()
            .any(|import| imports.contains(&(MODULE, import.name())))
}

fn select(module: &Module, servlet: bool, wasm: &[u8]) -> Result<Vec<u8>> {
    let engine = module.engine();
    let imports: HashSet<_> = module.imports().map(|i| (i.module(), i.name())).collect();
    let mut plan = vec![0; SERVICES + archive::SERVICE_COUNT];
    plan[SERVLET] = servlet as u8;
    plan[SYSTEM] = imports
        .iter()
        .any(|(m, _)| !matches!(*m, MODULE | foreign_upcalls::MODULE) && !m.starts_with("javawc."))
        as u8;
    plan[COMMAND_HOST] = (!servlet && needs_command_host(plan[SYSTEM] != 0, &imports)) as u8;
    plan[PROCESS_EXIT] = javawc::wasm::uses_core_process_exit(wasm) as u8;

    // No guest code is executed. Use the actual registrations, including ABI
    // aliases, to discover which groups implement the application's imports.
    // Reuse the CLI's Host specialization for both command plans. The
    // selected services expose the same Wasm ABI for either store type.
    let probe = core_host::host(
        Path::new(""),
        &[],
        &[],
        &[],
        &Default::default(),
        wasm,
        None,
    )?;
    let mut store = Store::new(engine, probe);
    for (slot, register) in plan[SERVICES..].iter_mut().zip(archive::services()) {
        let mut group = Linker::new(engine);
        register(
            &mut group,
            core_host::runtime,
            Some(core_host::wasi),
            |_| None,
        )?;
        *slot = group
            .iter(&mut store)
            .any(|(m, n, _)| imports.contains(&(m, n))) as u8;
    }
    // Check the selected imports before invoking the native linker.
    if servlet {
        let mut linker = Linker::new(engine);
        archive::link_base(&mut linker, binary_servlet::runtime)?;
        for (slot, register) in plan[SERVICES..].iter().zip(archive::services()) {
            if *slot != 0 {
                register(
                    &mut linker,
                    binary_servlet::runtime,
                    None,
                    binary_servlet::exchange,
                )?;
            }
        }
        binary_servlet::link_servlet(&mut linker)?;
        let (host, _) = binary_servlet::Host::prepare(
            archive::Runtime::new(&[], &[], Vec::new(), None),
            module,
            wasm,
            binary_servlet::routes(wasm).context("missing Servlet routes")?,
            "",
            None,
            &[],
            Default::default(),
            None,
        )?;
        let mut servlet_store = Store::new(engine, host);
        verify(
            linker,
            module,
            &mut servlet_store,
            binary_servlet::runtime,
            None,
        )?;
    } else {
        let mut linker = Linker::new(engine);
        archive::link_base(&mut linker, core_host::runtime)?;
        for (slot, register) in plan[SERVICES..].iter().zip(archive::services()) {
            if *slot != 0 {
                register(
                    &mut linker,
                    core_host::runtime,
                    (plan[COMMAND_HOST] != 0).then_some(core_host::wasi),
                    |_| None,
                )?;
            }
        }
        if plan[SYSTEM] != 0 {
            core_host::link_system(&mut linker, plan[PROCESS_EXIT] != 0)?;
        }
        verify(
            linker,
            module,
            &mut store,
            core_host::runtime,
            (plan[COMMAND_HOST] != 0).then_some(core_host::wasi),
        )?;
    }
    Ok(plan)
}

fn verify<T: 'static>(
    mut linker: Linker<T>,
    module: &Module,
    store: &mut Store<T>,
    runtime: fn(&mut T) -> &mut archive::Runtime,
    wasi: Option<fn(&mut T) -> &mut wasmtime_wasi::p1::WasiP1Ctx>,
) -> Result<()> {
    for helper in helpers(module) {
        match helper {
            Helper::Registry => {
                for import in module
                    .imports()
                    .filter(|i| i.module() == foreign_upcalls::MODULE)
                {
                    linker.func_new(
                        import.module(),
                        import.name(),
                        import.ty().unwrap_func().clone(),
                        |_, _, _| unreachable!(),
                    )?;
                }
            }
            Helper::Function { name, .. } => {
                let import = module
                    .imports()
                    .find(|i| i.module() == MODULE && i.name() == name)
                    .unwrap();
                linker.func_new(
                    MODULE,
                    name,
                    import.ty().unwrap_func().clone(),
                    |_, _, _| unreachable!(),
                )?;
            }
        }
    }
    // Ordinary Wasm uses per-store class state and dispatch imports.
    // Register these after the helper stubs so validation needs no runtime compiler.
    archive::bind_class_linkage(&mut *store, runtime, wasi, &mut linker, module)?;
    linker.instantiate_pre(module).map_err(|error| anyhow::anyhow!(
        "native application requires an unavailable host import or runtime code generation: {error:#}"
    ))?;
    Ok(())
}

fn write_image(file: &mut fs::File, image: &[u8]) -> Result<()> {
    file.write_all(&(image.len() as u64).to_le_bytes())?;
    file.write_all(image)?;
    Ok(())
}

fn write_helpers(file: &mut fs::File, module: &Module, engine: &Engine) -> Result<()> {
    for helper in helpers(module) {
        let bytes = match helper {
            Helper::Registry => foreign_upcalls::registry(),
            Helper::Function { name, export } => {
                let (_, release) = name.split_once('/').unwrap();
                let version = release.parse().map_err(anyhow::Error::msg)?;
                if export == "step" {
                    javawc::wasm::compile_array_list_step(version)?
                } else {
                    javawc::java::identifier::compile_loop_table(version)?
                }
            }
        };
        write_image(file, &engine.precompile_module(&bytes)?)?;
    }
    Ok(())
}

pub(crate) fn build(wasm: &[u8], output: &Path) -> Result<()> {
    use javawc::wasm::archive_runtime as abi;
    ensure!(
        wasmparser::Parser::is_core_wasm(wasm),
        "native requires a core Wasm module"
    );
    let records_data = metadata(wasm)?;
    let has = |name| binary_servlet::section(&records_data, name).is_some();
    let servlet = has(abi::SERVLET_SECTION);
    let desktop = has(abi::DESKTOP_SECTION);
    ensure!(
        !has(javawc::wasm::split::SECTION),
        "native requires an unsplit module"
    );
    ensure!(
        !has(abi::BROWSER_SECTION),
        "Web AWT requires javawc-cli run"
    );
    ensure!(
        servlet || has(abi::COMMAND_SECTION),
        "native requires a JavaWC command or Servlet"
    );
    ensure!(
        !(desktop && servlet),
        "conflicting desktop and Servlet entries"
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    ensure!(
        root.join("src/native_main.rs").is_file(),
        "native builds require the matching JavaWC source tree at {}",
        root.display()
    );
    let engine = super::super::archive_engine(
        javawc::wasm::uses_thread_scheduler(&records_data),
        archive::stack_trace::section(wasm).is_some(),
    )?;
    let module = Module::from_binary(&engine, wasm)
        .map_err(|e| anyhow::anyhow!("compiling native application: {e:#}"))?;
    let plan = select(&module, servlet, wasm)?;
    let temp = tempfile::Builder::new()
        .prefix("javawc-native-")
        .tempdir()?;
    let code = temp.path().join("app.aot");
    let records = temp.path().join("metadata.wasm");
    let selection = temp.path().join("selection");
    let mut file = fs::File::create(&code)?;
    write_image(&mut file, &module.serialize()?)?;
    write_helpers(&mut file, &module, &engine)?;
    drop(file);
    fs::write(&records, records_data)?;
    fs::write(&selection, &plan)?;
    drop(module);
    drop(engine);

    // Only the small launcher is specialized per image. The host library
    // uses the checkout's usual release directory across native builds.
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staging = tempfile::Builder::new()
        .prefix(".javawc-")
        .tempdir_in(parent)?;
    // rustc interprets commas in --emit paths as output separators. Keep
    // user-supplied paths out of that argument, including non-UTF-8 names.
    let executable = temp
        .path()
        .canonicalize()?
        .join(format!("application{}", std::env::consts::EXE_SUFFIX));
    let path = executable
        .to_str()
        .context("native builds require a UTF-8 temporary directory")?;
    ensure!(
        !path.contains(','),
        "native builds require a temporary directory without commas"
    );
    let wrapper = root.join("tools/low-load");
    let mut cargo = if cfg!(target_os = "linux") && wrapper.is_file() {
        let mut command = Command::new(wrapper);
        command.arg("cargo");
        command
    } else {
        Command::new("cargo")
    };
    cargo
        .current_dir(root)
        .env("JAVAWC_NATIVE_CODE", &code)
        .env("JAVAWC_NATIVE_METADATA", &records)
        .env("JAVAWC_NATIVE_SELECTION", &selection)
        .args([
            "rustc",
            "--release",
            "--locked",
            "--offline",
            "--no-default-features",
            "--features",
            "native-runtime",
            "--bin",
            "javawc-native",
            "--",
            "--cfg",
            "javawc_image",
            "-Cstrip=symbols",
        ])
        .arg(format!("--emit=link={path}"));
    if desktop {
        cargo.args(["--cfg", "javawc_desktop"]);
    }
    ensure!(
        cargo
            .status()
            .context("starting Cargo for the native host")?
            .success(),
        "building the native host failed"
    );
    let staged = staging.path().join("application");
    fs::copy(&executable, &staged).context("copying native executable")?;
    fs::rename(&staged, output).with_context(|| format!("publishing {}", output.display()))?;
    eprintln!(
        "{}: {} bytes, {} of {} archive service groups, {} host",
        output.display(),
        fs::metadata(output)?.len(),
        plan[SERVICES..].iter().filter(|v| **v != 0).count(),
        archive::SERVICE_COUNT,
        if servlet {
            "servlet"
        } else if plan[COMMAND_HOST] != 0 {
            "system"
        } else {
            "archive"
        }
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_host_dependencies() {
        let mut imports = HashSet::from([
            (MODULE, Import::PrintText.name()),
            (MODULE, Import::ReadArgument.name()),
            (MODULE, Import::Exit.name()),
        ]);
        assert!(!needs_command_host(false, &imports));
        assert!(needs_command_host(true, &imports));
        for input in [Import::SystemInputRead, Import::NioSocketInherited] {
            let key = (MODULE, input.name());
            imports.insert(key);
            assert!(needs_command_host(false, &imports));
            imports.remove(&key);
        }
    }
}

//! Embedded Wasmtime execution for core modules that use Java runtime services.

mod descriptor_aliases;

use std::{
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    fs::File,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

use anyhow::{Context, Result, bail};
use javawc::wasm::{foreign_upcalls, nio_file_abi};
use wasmtime::{Caller, Extern, Linker, Store, Val, ValType};
use wasmtime_wasi::{
    FsPerms, I32Exit, WasiCtx,
    filesystem::{Descriptor, WasiFilesystemView},
    p1::{self, WasiP1Ctx},
};

use super::file_channel::{copy as file_copy, direct};
use super::{
    checksum, container_metrics, file_locks, finalization, heap, native_memory, network, signals,
    terminal_echo, timezone, unix_filesystem, zip_stream,
};

pub(super) struct Host {
    archive: super::archive::Runtime,
    wasi: WasiP1Ctx,
    container_metrics: Option<container_metrics::Snapshot>,
    network: network::Network,
    datagrams: super::datagrams::Datagrams,
    timezone: timezone::Output,
    native_memory: native_memory::Memory,
    file_locks: file_locks::Locks,
    direct_files: direct::Files,
    zip_streams: zip_stream::Streams,
    terminal_echo: terminal_echo::Echo,
    signals: signals::Signals,
    files_before_open: HashSet<u32>,
    opened_files: HashMap<i32, (u32, Weak<File>)>,
    descriptor_aliases: descriptor_aliases::Aliases,
}

pub(super) fn requires_runtime(bytes: &[u8]) -> bool {
    use wasmparser::{Parser, Payload};
    Parser::is_core_wasm(bytes)
        && (javawc::wasm::uses_thread_scheduler(bytes)
            || javawc::wasm::uses_core_process_exit(bytes)
            || Parser::new(0)
                .parse_all(bytes)
                .map_while(std::result::Result::ok)
                .any(|payload| match payload {
                    Payload::CustomSection(s) if s.name() == javawc::wasm::split::SECTION => true,
                    Payload::ImportSection(section) => {
                        section.into_imports().flatten().any(|item| {
                            matches!(
                                item.module,
                                javawc::wasm::archive_runtime::MODULE
                                    | unix_filesystem::CORE_MODULE
                                    | heap::CORE_MODULE
                                    | finalization::MODULE
                                    | network::CORE_MODULE
                                    | timezone::CORE_MODULE
                                    | checksum::CORE_MODULE
                                    | zip_stream::CORE_MODULE
                                    | native_memory::CORE_MODULE
                                    | super::file_channel::CORE_MODULE
                                    | direct::CORE_MODULE
                                    | file_copy::CORE_MODULE
                                    | file_locks::CORE_MODULE
                                    | native_memory::MAPPED_MODULE
                                    | native_memory::METRICS_MODULE
                                    | native_memory::PERF_MODULE
                                    | container_metrics::CORE_MODULE
                                    | foreign_upcalls::MODULE
                                    | terminal_echo::CORE_MODULE
                                    | javawc::wasm::signals::MODULE
                            )
                        })
                    }
                    Payload::CustomSection(section) => {
                        section.name() == javawc::wasm::archive_runtime::COMMAND_SECTION
                    }
                    _ => false,
                }))
}

// Keep successful launch probes only when we already know the embedded
// loader will need the bytes. External execution still streams one at a time.
pub(super) struct Preloads<'a> {
    #[cfg(feature = "compiler")]
    pub(super) display: Option<super::browser::Display>,
    paths: &'a [(String, PathBuf, OsString)],
    inspected: HashMap<&'a str, Vec<u8>>,
}

impl<'a> Preloads<'a> {
    pub fn new(paths: &'a [(String, PathBuf, OsString)]) -> Self {
        Self {
            #[cfg(feature = "compiler")]
            display: None,
            paths,
            inspected: HashMap::new(),
        }
    }

    pub fn inspect(&mut self, core: &[u8]) -> (bool, bool) {
        let mut runtime = requires_runtime(core);
        let mut properties = javawc::wasm::uses_vm_launch_properties(core);
        for (name, path, _) in self.paths {
            if runtime && properties {
                break;
            }
            // Leave read errors to the loader with its original context.
            if let Ok(bytes) = std::fs::read(path) {
                runtime = runtime || requires_runtime(&bytes);
                properties = properties || javawc::wasm::uses_vm_launch_properties(&bytes);
                if runtime {
                    self.inspected.insert(name, bytes);
                }
            }
        }
        (runtime, properties)
    }
}

pub(super) fn runtime(host: &mut Host) -> &mut super::archive::Runtime {
    &mut host.archive
}

pub(super) fn wasi(host: &mut Host) -> &mut WasiP1Ctx {
    &mut host.wasi
}

pub(super) fn link_system(linker: &mut Linker<Host>, process_exit: bool) -> Result<()> {
    p1::add_to_linker_sync(linker, |host: &mut Host| &mut host.wasi)?;
    descriptor_aliases::link(linker)?;
    if process_exit {
        // Wasmtime's Preview 1 shim otherwise rejects exit statuses from 126 to 255.
        linker.allow_shadowing(true);
        linker.func_wrap(
            "wasi_snapshot_preview1",
            "proc_exit",
            |status: i32| -> wasmtime::Result<()> { Err(I32Exit(status & 255).into()) },
        )?;
        linker.allow_shadowing(false);
    }
    linker.func_wrap(unix_filesystem::CORE_MODULE, "query-at", query_at)?;
    linker.func_wrap(
        container_metrics::CORE_MODULE,
        "query",
        |mut caller: Caller<'_, Host>, kind: i32| {
            let host = caller.data_mut();
            let snapshot = host
                .container_metrics
                .get_or_insert_with(|| container_metrics::Snapshot::capture(&host.archive.mounts));
            snapshot.query(kind)
        },
    )?;
    heap::link_core(linker)?;
    finalization::link(linker, |host| &mut host.archive.finalizers)?;
    network::link_core(linker, |host| &mut host.network)?;
    network::link_core_proxies(linker, |host| (&mut host.network, &mut host.wasi))?;
    super::datagrams::link_core(linker, |host| {
        (&mut host.datagrams, &mut host.native_memory)
    })?;
    super::datagrams::selector::link_core(linker, |host| {
        (&mut host.datagrams, &mut host.native_memory)
    })?;
    super::datagrams::pipe::link_core(linker, |host| &mut host.datagrams)?;
    super::datagrams::inherited::link_core(linker, |host| &mut host.datagrams)?;
    super::datagrams::tcp::link_core(linker, |host| &mut host.datagrams)?;
    super::datagrams::options::link_core(linker, |host| &mut host.datagrams)?;
    super::datagrams::native_tcp::link_core(linker, |host| &mut host.datagrams)?;
    super::datagrams::multicast::link_core(linker, |host| &mut host.datagrams)?;
    super::datagrams::unix_domain::link_core(linker, |host| {
        (
            &mut host.datagrams,
            &mut host.native_memory,
            &host.archive.mounts,
        )
    })?;
    super::datagrams::selector::link_poll_core(linker, |host| {
        (&mut host.datagrams, &mut host.native_memory)
    })?;
    timezone::link_core(linker, |host| (&mut host.timezone, &mut host.wasi))?;
    native_memory::link_core(linker, |host| &mut host.native_memory)?;
    super::file_channel::link_core(linker, |host| &host.native_memory)?;
    checksum::link_core(linker, |host| &host.native_memory)?;
    zip_stream::link_core(linker, |host| (&host.zip_streams, &host.native_memory))?;
    terminal_echo::link_core(linker, |host| &mut host.terminal_echo)?;
    signals::link_core(linker, |host| &mut host.signals)?;
    linker.func_wrap(
        native_memory::MAPPED_MODULE,
        "track-file-open-start",
        |mut caller: Caller<'_, Host>| {
            let host = caller.data_mut();
            host.files_before_open.clear();
            host.files_before_open
                .extend(host.wasi.filesystem().table.iter_mut().map(|(id, _)| id));
        },
    )?;
    linker.func_wrap(
        native_memory::MAPPED_MODULE,
        "track-file-open-end",
        |mut caller: Caller<'_, Host>, fd: i32| {
            finish_file_open(caller.data_mut(), fd);
        },
    )?;
    linker.func_wrap(native_memory::MAPPED_MODULE, "map-file", map_file)?;
    linker.func_wrap(
        file_locks::CORE_MODULE,
        "lock",
        |mut caller: Caller<'_, Host>,
         fd: i32,
         blocking: i32,
         start: i64,
         length: i64,
         shared: i32| {
            let host = caller.data_mut();
            let Some(file) = opened_file(host, fd) else {
                return nio_file_abi::LOCK_FAILED;
            };
            wasmtime_wasi::runtime::in_tokio(host.file_locks.lock(
                &file,
                blocking != 0,
                start,
                length,
                shared != 0,
            ))
        },
    )?;
    linker.func_wrap(
        file_locks::CORE_MODULE,
        "unlock",
        |mut caller: Caller<'_, Host>, fd: i32, start: i64, length: i64| {
            let host = caller.data_mut();
            let Some(file) = opened_file(host, fd) else {
                return nio_file_abi::LOCK_FAILED;
            };
            host.file_locks.unlock(&file.file, start, length)
        },
    )?;
    linker.func_wrap(
        file_locks::CORE_MODULE,
        "close",
        |mut caller: Caller<'_, Host>, fd: i32| {
            let host = caller.data_mut();
            if host.descriptor_aliases.is_duplicated(fd) {
                return 0;
            }
            release_tracked_file(host, fd)
        },
    )?;
    linker.func_wrap(
        direct::CORE_MODULE,
        "enable",
        |mut caller: Caller<'_, Host>, fd: i32, append: i32| {
            let host = caller.data_mut();
            let Some(file) = opened_file(host, fd) else {
                return -1;
            };
            host.direct_files.enable(&file, append != 0)
        },
    )?;
    linker.func_wrap(
        direct::CORE_MODULE,
        "active",
        |mut caller: Caller<'_, Host>, fd: i32| {
            let host = caller.data_mut();
            i32::from(
                !host.direct_files.is_empty()
                    && opened_file(host, fd)
                        .is_some_and(|file| host.direct_files.get(&file.file).is_some()),
            )
        },
    )?;
    linker.func_wrap(
        direct::CORE_MODULE,
        "transfer",
        |mut caller: Caller<'_, Host>,
         fd: i32,
         address: i64,
         count: i32,
         offset: i64,
         flags: i32| {
            let host = caller.data_mut();
            let Some(file) =
                opened_file(host, fd).and_then(|file| host.direct_files.get(&file.file).cloned())
            else {
                return Ok(nio_file_abi::FAILED);
            };
            wasmtime_wasi::runtime::in_tokio(file.transfer(
                &mut host.native_memory,
                address,
                count,
                offset,
                flags,
            ))
        },
    )?;

    linker.func_wrap(
        file_copy::CORE_MODULE,
        "copy-range",
        |mut caller: Caller<'_, Host>,
         source: i32,
         target: i32,
         read_at: i64,
         write_at: i64,
         count: i64| {
            let host = caller.data_mut();
            let (Some(source), Some(target)) =
                (opened_file(host, source), opened_file(host, target))
            else {
                return Ok(nio_file_abi::UNSUPPORTED_CASE);
            };
            if host.direct_files.get(&source.file).is_some()
                || host.direct_files.get(&target.file).is_some()
            {
                return Ok(nio_file_abi::UNSUPPORTED_CASE);
            }
            wasmtime_wasi::runtime::in_tokio(file_copy::transfer(
                source, target, read_at, write_at, count,
            ))
        },
    )?;
    linker.func_wrap(
        file_copy::CORE_MODULE,
        "identity",
        |mut caller: Caller<'_, Host>, fd: i32| {
            opened_file(caller.data_mut(), fd)
                .as_ref()
                .and_then(file_copy::identity)
                .map_or((1_i32, 0_i64, 0_i64), |(device, inode)| {
                    (0, device as i64, inode as i64)
                })
        },
    )?;

    Ok(())
}

pub(super) fn host(
    path: &Path,
    arguments: &[OsString],
    directories: &[(PathBuf, String)],
    environment: &[(String, String)],
    processes: &super::archive::process::Capabilities,
    bytes: &[u8],
    cache: Option<&super::aot_cache::Cache>,
) -> Result<Host> {
    let argv: Vec<_> = std::iter::once(path.as_os_str())
        .chain(arguments.iter().map(OsString::as_os_str))
        .map(OsStr::to_string_lossy)
        .collect();
    let mut builder = WasiCtx::builder();
    builder.inherit_stdio().args(&argv).envs(environment);
    for (host, guest) in directories {
        builder
            .preopened_dir(host, guest, FsPerms::ReadWrite)
            .map_err(|error| error.context(format!("preopening {} for {guest}", host.display())))?;
    }
    let datagrams = super::datagrams::Datagrams::for_command(&mut builder);
    let mut wasi = builder.build_p1();
    let mounts = unix_filesystem::mounts(&mut wasi)?;
    let mut archive =
        super::archive::Runtime::command(bytes, path, arguments, environment, mounts, cache)?;
    archive.share_command_streams(&datagrams);
    archive.processes = processes.clone();
    Ok(Host {
        archive,
        wasi,
        container_metrics: None,
        network: network::Network::default(),
        datagrams,
        timezone: timezone::Output::default(),
        native_memory: native_memory::Memory::default(),
        file_locks: file_locks::Locks::default(),
        direct_files: direct::Files::default(),
        zip_streams: zip_stream::Streams::default(),
        terminal_echo: terminal_echo::Echo::for_inherited_stdin(),
        signals: signals::Signals::for_command(),
        files_before_open: HashSet::new(),
        opened_files: HashMap::new(),
        descriptor_aliases: descriptor_aliases::Aliases::default(),
    })
}

#[cfg(feature = "compiler")]
pub(super) fn run(
    bytes: &[u8],
    path: &Path,
    invoke: Option<&OsStr>,
    arguments: &[OsString],
    directories: &[(PathBuf, String)],
    environment: &[(String, String)],
    processes: &super::archive::process::Capabilities,
    mut inputs: Preloads<'_>,
    cache: Option<&super::aot_cache::Cache>,
) -> Result<()> {
    #[cfg(feature = "compiler")]
    let display = inputs.display.take();
    let (libraries, preloads) = {
        let libraries =
            super::split::Libraries::open_inspected(bytes, path, inputs.paths, &mut inputs.inspected)?;
        let preloads = if libraries.is_empty() {
            inputs.paths
        } else {
            &[]
        };
        let preloads = preloads
            .iter()
            .map(|(name, path, _)| {
                let bytes = match inputs.inspected.remove(name.as_str()) {
                    Some(bytes) => bytes,
                    None => std::fs::read(path)
                        .with_context(|| format!("reading Wasm module {}", path.display()))?,
                };
                Ok((name, bytes))
            })
            .collect::<Result<Vec<_>>>()?;
        (libraries, preloads)
    };
    let scheduler = std::iter::once(bytes)
        .chain(preloads.iter().map(|(_, bytes)| bytes.as_slice()))
        .any(javawc::wasm::uses_thread_scheduler);
    let java_traces = std::iter::once(bytes)
        .chain(preloads.iter().map(|(_, bytes)| bytes.as_slice()))
        .any(|bytes| super::archive::stack_trace::section(bytes).is_some());
    let engine = super::archive_engine(scheduler, java_traces)?;
    let (module, compilation) = super::archive::compile_module(&engine, bytes, cache);
    let module = module?;
    let mut linker = Linker::new(&engine);
    {
        super::archive::link(&mut linker, runtime, Some(wasi))?;
        #[cfg(feature = "compiler")]
        super::browser::Display::link(display, &mut linker)?;
        link_system(
            &mut linker,
            javawc::wasm::uses_core_process_exit(bytes)
                || preloads.iter().any(|(_, bytes)| javawc::wasm::uses_core_process_exit(bytes)),
        )?;
    }
    let host = host(path, arguments, directories, environment, processes, bytes, cache)?;
    let mut store = Store::new(&engine, host);
    store
        .data_mut()
        .archive
        .register_module_metadata(&module, bytes, compilation)?;
    let dependencies = preloads
        .into_iter()
        .map(|(name, bytes)| {
            let (module, compilation) = super::archive::compile_module(&engine, &bytes, cache);
            let module = module?;
            store
                .data_mut()
                .archive
                .register_module_metadata(&module, &bytes, compilation)?;
            Ok((name, module))
        })
        .collect::<Result<Vec<_>>>()?;
    let _java = store.data().archive.enter_java();
    {
        if std::iter::once(&module)
            .chain(dependencies.iter().map(|(_, module)| module))
            .any(|module| {
                module
                    .imports()
                    .any(|import| import.module() == foreign_upcalls::MODULE)
            })
        {
            let (registry, compilation) =
                super::archive::compile_module(&engine, &foreign_upcalls::registry(), cache);
            let registry = registry?;
            store.data_mut().archive.record_compilation(compilation);
            let instance = linker.instantiate(&mut store, &registry)?;
            store.data_mut().archive.record_native_image(&registry);
            linker.instance(&mut store, foreign_upcalls::MODULE, instance)?;
        }
        for (name, dependency) in dependencies {
            super::archive::bind_class_linkage(
                &mut store,
                |host| &mut host.archive,
                Some(|host| &mut host.wasi),
                &mut linker,
                &dependency,
            )?;
            linker.module(&mut store, name, &dependency)?;
        }
        super::archive::bind_class_linkage(
            &mut store,
            |host| &mut host.archive,
            Some(|host| &mut host.wasi),
            &mut linker,
            &module,
        )?;
    }
    let instance = linker.instantiate(&mut store, &module)?;
    libraries.bind(&mut store, &mut linker, instance, cache, |host| {
        &mut host.archive
    })?;
    invoke_entry(store, instance, runtime, invoke, arguments)
}

pub(super) fn invoke_entry<T: 'static>(
    mut store: Store<T>,
    instance: wasmtime::Instance,
    runtime: fn(&mut T) -> &mut super::archive::Runtime,
    invoke: Option<&OsStr>,
    arguments: &[OsString],
) -> Result<()> {
    let resolver = instance.get_func(
        &mut store,
        javawc::wasm::dynamic_class::RESOLVE_ARCHIVE_CLASS,
    );
    runtime(store.data_mut()).archive_class_resolver = resolver;
    if invoke.is_some()
        && let Ok(initialize) = instance.get_typed_func::<(), ()>(&mut store, "_initialize")
    {
        initialize.call(&mut store, ())?;
    }
    let entry = invoke
        .unwrap_or(OsStr::new("_start"))
        .to_str()
        .context("entry point must be UTF-8")?;
    let function = instance
        .get_func(&mut store, entry)
        .with_context(|| format!("no core function named {entry}"))?;
    let ty = function.ty(&store);
    let mut params = Vec::new();
    if invoke.is_some() {
        if ty.params().len() != arguments.len() {
            bail!("{entry} expects {} arguments", ty.params().len());
        }
        for (value, ty) in arguments.iter().zip(ty.params()) {
            let value = value.to_str().context("export arguments must be UTF-8")?;
            params.push(match ty {
                ValType::I32 => Val::I32(value.parse()?),
                ValType::I64 => Val::I64(value.parse()?),
                ValType::F32 => Val::F32(value.parse::<f32>()?.to_bits()),
                ValType::F64 => Val::F64(value.parse::<f64>()?.to_bits()),
                _ => bail!("unsupported core argument type {ty}"),
            });
        }
    }
    let mut results = vec![Val::I32(0); ty.results().len()];
    let called = function.call(&mut store, &params, &mut results);
    super::archive::report_gc(&mut store, runtime);
    called?;
    for result in results {
        match result {
            Val::I32(value) => println!("{value}"),
            Val::I64(value) => println!("{value}"),
            Val::F32(value) => println!("{}", f32::from_bits(value)),
            Val::F64(value) => println!("{}", f64::from_bits(value)),
            _ => bail!("unsupported core result type"),
        }
    }
    Ok(())
}

fn finish_file_open(host: &mut Host, fd: i32) {
    let filesystem = host.wasi.filesystem();
    // Preview 1 owns the fd-to-resource table. The compiler brackets the
    // single synchronous path_open call while no other guest code can run,
    // so its new file descriptor is the only new file resource.
    let mut opened = filesystem.table.iter_mut().filter_map(|(id, value)| {
        if host.files_before_open.contains(&id) {
            return None;
        }
        let Descriptor::File(file) = value.downcast_ref::<Descriptor>()? else {
            return None;
        };
        Some((id, Arc::downgrade(&file.file)))
    });
    if let Some((_, old)) = host.opened_files.remove(&fd)
        && let Some(file) = old.upgrade()
    {
        host.direct_files.close(&file);
        host.file_locks.close(&file);
    }
    if let Some(file) = opened.next()
        && opened.next().is_none()
    {
        host.opened_files.insert(fd, file);
    }
}

fn map_file(
    mut caller: Caller<'_, Host>,
    fd: i32,
    mode: i32,
    position: i64,
    length: i64,
    sync: i32,
) -> i64 {
    let host = caller.data_mut();
    let Some(descriptor) = opened_file(host, fd) else {
        return -1;
    };
    host.native_memory
        .map(descriptor, mode, position, length, sync != 0)
}

fn opened_file(host: &mut Host, fd: i32) -> Option<wasmtime_wasi::filesystem::File> {
    backing_file(host, host.descriptor_aliases.resolve(fd)?)
}

fn release_tracked_file(host: &mut Host, fd: i32) -> i32 {
    let file = backing_file(host, fd);
    host.opened_files.remove(&fd);
    file.map_or(0, |file| {
        host.direct_files.close(&file.file);
        host.file_locks.close(&file.file)
    })
}

fn backing_file(host: &mut Host, fd: i32) -> Option<wasmtime_wasi::filesystem::File> {
    use wasmtime::component::Resource;

    let (id, file) = host.opened_files.get(&fd)?;
    let filesystem = host.wasi.filesystem();
    let Ok(Descriptor::File(descriptor)) = filesystem.table.get(&Resource::new_borrow(*id)) else {
        return None;
    };
    // A closed fd and a recycled resource-table index cannot select a file
    // opened by a different path_open call.
    Weak::ptr_eq(file, &Arc::downgrade(&descriptor.file)).then(|| descriptor.clone())
}

fn query_at(
    mut caller: Caller<'_, Host>,
    mount: i32,
    mount_size: i32,
    path: i32,
    path_size: i32,
    argument: i32,
    operation: i32,
) -> i64 {
    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        return 0;
    };
    let memory = memory.data(&caller);
    let text = |start: i32, len: i32| {
        let start = usize::try_from(start).ok()?;
        let len = usize::try_from(len).ok().filter(|&len| len <= 16_384)?;
        std::str::from_utf8(memory.get(start..start.checked_add(len)?)?).ok()
    };
    let (Some(mount), Some(path)) = (text(mount, mount_size), text(path, path_size)) else {
        return 0;
    };
    caller
        .data()
        .archive
        .mounts
        .iter()
        .find(|(name, _)| name == mount)
        .map_or(0, |(_, directory)| {
            unix_filesystem::query_at(directory, path, argument, operation)
        })
}

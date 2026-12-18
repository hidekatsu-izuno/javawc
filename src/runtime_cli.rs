//! Wasmtime CLI and embedded runtime entry points.

#[cfg(feature = "compiler")]
mod aot_cache;
#[cfg(not(feature = "compiler"))]
use native::launch as aot_cache;
pub(crate) mod native;
mod archive;
mod binary_servlet;
#[cfg(feature = "compiler")]
pub(super) mod browser;
mod checksum;
mod component_host;
mod container_metrics;
mod core_host;
mod datagrams;
mod file_channel;
mod file_locks;
mod finalization;
mod heap;
mod host_text;
mod http_host;
mod http_io;
mod http_tls;
mod native_memory;
mod network;
mod servlet_connection;
mod servlet_host;
mod servlet_path;
mod servlet_realm;
mod servlet_transport;
mod servlet_routing;
mod servlet_tls;
mod signals;
mod split;
mod terminal_echo;
mod timezone;
mod tls;
mod unix_filesystem;
mod zip_stream;

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use javawc::java::{
    JavaVersion,
    binary_archive::{BinaryArchive, ModuleOptions},
};

fn current_time_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or_else(
        |before| -(before.duration().as_millis() as i64),
        |after| after.as_millis() as i64,
    )
}

pub(super) fn is_assertion_switch(option: &str) -> bool {
    archive::assertions::is_switch(option)
}

const RUNTIME_HELP: &str = "\
Usage: javawc-cli run [--no-aot-cache] [-Dkey=value] [--env NAME=VALUE] [--dir HOST[::GUEST]] [--module NAME=PATH] [--invoke EXPORT] <file.wasm> [-- args...]
       javawc-cli run [--no-aot-cache] [--java-version 8|11|17|21|25] [--enable-preview] [--keep-assertions] [--enable-opentelemetry | --disable-opentelemetry] [--no-javax-to-jakarta] [--module-path PATHS] <app.jar|app.war> [-- args...]
       javawc-cli serve [--module NAME=PATH] [--no-aot-cache] [-Dkey=value] [--env NAME=VALUE] [--dir HOST[::GUEST]] [--listen ADDRESS] [--handler EXPORT] [--context-path PATH] [--max-locales COUNT] [--realm PATH] [--https-redirect-origin https://HOST[:PORT]] [--tls-cert PEM_CHAIN --tls-key PEM_KEY] <deployment.wasm>
Use --config FILE to load command options from jwc.config.json.
For --main-class and --applet-class artifacts, run is headless and serve provides the browser display.

Use --keep-assertions to retain Java assertions when running a JAR or WAR.
Assertion switches are -ea[:SELECTOR], -da[:SELECTOR], -esa, and -dsa.
Module launch options are --add-modules, --add-reads, --add-exports, --add-opens, and --enable-native-access.
For embedded run, --allow-process NAME=ABSOLUTE_PATH maps a Java command to a host executable.
Set JAVAWC_WASMTIME to select the external Wasmtime executable. Binary archive commands, Servlet, HTTP proxy, Unix filesystem, GC heap, native memory, network, and thread scheduler services use embedded Wasmtime. Core --invoke also uses embedded Wasmtime if the default executable is missing.";

#[cfg(feature = "compiler")]
pub fn run(action: &str, mut args: impl Iterator<Item = OsString>) -> Result<ExitCode, String> {
    let external = std::env::var_os("JAVAWC_WASMTIME");
    let executable = external
        .as_deref()
        .unwrap_or_else(|| OsStr::new("wasmtime"));
    let mut command = Command::new(executable);
    command.arg(action);

    let mut module = None;
    let mut names = HashSet::new();
    let mut preloads = Vec::new();
    let mut invoke = None;
    let mut java_version = None;
    let mut module_path = None;
    let mut module_options = ModuleOptions::default();
    let mut preview = false;
    let mut keep_assertions = false;
    let mut opentelemetry = None;
    let mut remap_javax = true;
    let mut addr = None;
    let mut handler = None;
    let mut realm = None;
    let mut context_path = None;
    let mut https_redirect = None;
    let mut max_locales = None;
    let mut tls_cert = None;
    let mut tls_key = None;
    let mut directories = Vec::new();
    let mut environment = Vec::new();
    let mut processes = archive::process::Capabilities::default();
    let mut vm_arguments = Vec::new();
    let mut assertion_arguments = Vec::new();
    let mut trailing = Vec::new();
    let mut embedded_invoke = None;
    let mut aot_enabled = true;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => return crate::show_help(RUNTIME_HELP),
            Some("--") => {
                trailing.extend(args);
                break;
            }
            Some("--no-aot-cache") => aot_enabled = false,
            Some("--module") if matches!(action, "run" | "serve") => {
                let spec = args.next().ok_or("--module requires NAME=PATH")?;
                let (name, path) = spec
                    .to_str()
                    .and_then(|spec| spec.split_once('='))
                    .ok_or("--module requires NAME=PATH")?;
                if name.is_empty() || path.is_empty() || !names.insert(name.to_owned()) {
                    return Err(
                        "each --module requires a unique, nonempty module name and path".into(),
                    );
                }
                preloads.push((name.to_owned(), PathBuf::from(path), spec));
            }
            Some("--invoke") if action == "run" && invoke.is_none() => {
                let name = args.next().ok_or("--invoke requires an export name")?;
                command.arg("--invoke").arg(&name);
                invoke = Some(name);
            }
            Some("--java-version") if action == "run" => {
                java_version = Some(
                    args.next()
                        .as_deref()
                        .and_then(OsStr::to_str)
                        .ok_or("--java-version requires a release number")?
                        .parse::<JavaVersion>()?,
                );
            }
            Some("--enable-opentelemetry") if action == "run" => opentelemetry = Some(true),
            Some("--disable-opentelemetry") if action == "run" => opentelemetry = Some(false),
            Some("--keep-assertions") if action == "run" => keep_assertions = true,
            Some("--enable-preview") if action == "run" => {
                preview = true;
                vm_arguments.push("--enable-preview".to_owned());
            }
            Some("--module-path") if action == "run" && module_path.is_none() => {
                module_path = Some(args.next().ok_or("--module-path requires a path list")?);
            }
            Some(option) if action == "run" && crate::is_module_option(option) => {
                crate::read_module_option(option, &mut module_options, &mut args)?;
            }
            Some("--javax-to-jakarta") if action == "run" => remap_javax = true,
            Some("--no-javax-to-jakarta") if action == "run" => remap_javax = false,
            Some("--dir") => {
                let spec = args.next().ok_or("--dir requires HOST[::GUEST]")?;
                let text = spec.to_str().ok_or("--dir requires a UTF-8 path")?;
                let (host, guest) = text.split_once("::").unwrap_or((text, text));
                if host.is_empty() || guest.is_empty() {
                    return Err("--dir requires nonempty host and guest paths".into());
                }
                directories.push((PathBuf::from(host), guest.to_owned()));
                command.arg("--dir").arg(spec);
            }
            Some("--env") => {
                let spec = args.next().ok_or("--env requires NAME=VALUE")?;
                let (name, value) = spec
                    .to_str()
                    .and_then(|text| text.split_once('='))
                    .filter(|(name, _)| !name.is_empty())
                    .ok_or("--env requires a UTF-8 name and value in NAME=VALUE form")?;
                environment.push((name.to_owned(), value.to_owned()));
            }
            Some("--allow-process") if action == "run" => {
                let spec = args
                    .next()
                    .ok_or("--allow-process requires NAME=ABSOLUTE_PATH")?;
                let (name, executable) = spec
                    .to_str()
                    .and_then(|text| text.split_once('='))
                    .filter(|(name, path)| !name.is_empty() && Path::new(path).is_absolute())
                    .ok_or("--allow-process requires NAME=ABSOLUTE_PATH")?;
                if processes
                    .programs
                    .insert(name.to_owned(), PathBuf::from(executable))
                    .is_some()
                {
                    return Err(format!("duplicate --allow-process command {name}"));
                }
            }
            Some(option) if option.starts_with("-D") => {
                let property = &option[2..];
                let (key, value) = property.split_once('=').unwrap_or((property, ""));
                if key.is_empty() {
                    return Err("-D requires a nonempty property name".into());
                }
                let name = format!("{}{key}", javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX);
                environment.push((name, value.to_owned()));
                // The launcher properties have their own entries in OpenJDK's startup data.
                if !matches!(
                    key,
                    "java.class.path" | "sun.java.command" | "sun.java.launcher"
                ) {
                    vm_arguments.push(option.to_owned());
                }
            }
            Some(option) if is_assertion_switch(option) => {
                keep_assertions |= archive::assertions::enables(option);
                assertion_arguments.push(option.to_owned());
                vm_arguments.push(option.to_owned());
            }
            Some("--handler") if action == "serve" && handler.is_none() => {
                handler = Some(
                    args.next()
                        .and_then(|value| value.into_string().ok())
                        .ok_or("--handler requires a component export name")?,
                );
            }
            Some(option) if action == "serve" && is_listen_option(option) => {
                parse_listen(option, &mut args, &mut addr)?;
            }
            Some("--context-path") if action == "serve" && context_path.is_none() => {
                let value = args
                    .next()
                    .and_then(|p| p.into_string().ok())
                    .ok_or("--context-path requires a path")?;
                let path = if value == "/" { String::new() } else { value };
                if !servlet_path::valid_context(&path) {
                    return Err("--context-path requires / or a decoded absolute path without empty, dot or trailing segments".into());
                }
                context_path = Some(path);
            }
            Some("--max-locales") if action == "serve" && max_locales.is_none() => {
                max_locales = Some(parse_max_locales(args.next())?);
            }
            Some("--realm") if action == "serve" && realm.is_none() => {
                realm = Some(PathBuf::from(args.next().ok_or("--realm requires a path")?));
            }
            Some("--https-redirect-origin") if action == "serve" && https_redirect.is_none() => {
                let origin = args.next().and_then(|origin| origin.into_string().ok())
                    .ok_or("--https-redirect-origin requires an HTTPS origin")?;
                https_redirect = Some(servlet_transport::HttpsRedirect::parse(&origin)
                    .map_err(|error| format!("{error:#}"))?);
            }
            Some("--tls-cert") if action == "serve" && tls_cert.is_none() => {
                tls_cert = Some(PathBuf::from(args.next().ok_or("--tls-cert requires a PEM certificate path")?));
            }
            Some("--tls-key") if action == "serve" && tls_key.is_none() => {
                tls_key = Some(PathBuf::from(args.next().ok_or("--tls-key requires a PEM private key path")?));
            }
            Some(option) if option.starts_with('-') => {
                return Err(format!("unknown {action} option {option}"));
            }
            _ if module.is_none() => module = Some(PathBuf::from(arg)),
            _ => return Err("specify one Wasm file and put its arguments after --".into()),
        }
    }

    let module = module.ok_or(RUNTIME_HELP)?;
    let runtime_arguments = javawc::wasm::archive_runtime::management::RUNTIME_ARGUMENTS_ENV;
    environment.retain(|(name, _)| name != runtime_arguments);
    if !vm_arguments.is_empty() {
        let value = serde_json::to_string(&vm_arguments).expect("serialize VM input arguments");
        environment.push((runtime_arguments.to_owned(), value));
    }
    let class_path = format!(
        "{}java.class.path",
        javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX
    );
    if !environment.iter().any(|(name, _)| *name == class_path) {
        environment.push((class_path, module.to_string_lossy().into_owned()));
    }
    processes.directory = directories.first().map(|(host, _)| host.clone());
    if !assertion_arguments.is_empty() {
        use javawc::wasm::archive_runtime::ASSERTION_OPTIONS_ENV;

        let options =
            serde_json::to_string(&assertion_arguments).expect("serialize assertion switches");
        environment.retain(|(name, _)| name != ASSERTION_OPTIONS_ENV);
        environment.push((ASSERTION_OPTIONS_ENV.to_owned(), options));
    }
    let open_cache = || {
        if aot_enabled && processes.programs.is_empty() {
            aot_cache::Cache::open(&directories)
        } else {
            None
        }
    };
    let archive = action == "run"
        && module
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar") || ext.eq_ignore_ascii_case("war"));
    if archive {
        if invoke.is_some() {
            return Err("--invoke requires a Wasm artifact compiled with --entry".into());
        }
        let version = java_version.unwrap_or_default();
        let wasm = (|| -> anyhow::Result<_> {
            let input = fs::File::open(&module)?;
            let war = module
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("war"));
            let mut properties = archive::launch_properties(&environment);
            properties.extend(archive::command_properties(&module, &trailing));
            let extensions = properties.get("java.ext.dirs").cloned();
            let mut archive = BinaryArchive::open_deployment(
                input,
                version,
                war,
                properties,
                &environment.iter().cloned().collect(),
                module_path.is_none().then_some(module.as_path()),
            )?;
            if !war {
                archive.require_jar_main()?;
            }
            if let Some(dirs) = extensions {
                archive.install_extensions(&dirs)?;
            }
            archive.keep_assertions = keep_assertions;
            archive.opentelemetry = opentelemetry.unwrap_or(false);
            crate::configure_modules(
                &mut archive,
                &module,
                module_path.as_deref(),
                version,
                preview,
                remap_javax,
                module_options,
            )?;
            javawc::wasm::compile_binary_command_with_namespace(
                archive,
                version,
                preview,
                remap_javax,
            )
        })()
        .map_err(|error| format!("{}: {error:#}", module.display()))?;
        return embedded_status(core_host::run(
            &wasm,
            &module,
            None,
            &trailing,
            &directories,
            &environment,
            &processes,
            core_host::Preloads::new(&preloads),
            open_cache().as_ref(),
        ));
    }
    if opentelemetry.is_some() {
        return Err("OpenTelemetry provider selection requires a JAR or WAR".into());
    }
    if java_version.is_some() || preview {
        return Err("Java version and preview options require a JAR or WAR".into());
    }
    if module_path.is_some() {
        return Err("--module-path requires a JAR".into());
    }
    if !module_options.is_empty() {
        return Err("module options require archive conversion".into());
    }
    if action == "serve" && !trailing.is_empty() {
        return Err("serve accepts one HTTP component without guest arguments".into());
    }
    let read = |path: &Path| -> Result<Vec<u8>, String> {
        let bytes = read(path)?;
        if keep_assertions {
            use javawc::wasm::archive_runtime::STRIPPED_ASSERTIONS_SECTION;
            use wasmparser::{Parser, Payload};
            if Parser::new(0).parse_all(&bytes).any(|payload| {
                matches!(payload, Ok(Payload::CustomSection(s)) if s.name() == STRIPPED_ASSERTIONS_SECTION)
            }) {
                return Err(format!(
                    "{}: Java assertions were stripped. Recompile with --keep-assertions",
                    path.display()
                ));
            }
        }
        Ok(bytes)
    };
    let launch_properties = |enabled: bool, environment: &mut Vec<(String, String)>| {
        use javawc::wasm::{LAUNCH_COMMAND_ENV, LAUNCH_VM_ARGUMENTS_ENV};

        if enabled {
            let guest_command = std::iter::once(module.as_os_str())
                .chain(trailing.iter().map(OsString::as_os_str))
                .map(OsStr::to_string_lossy)
                .collect::<Vec<_>>()
                .join(" ");
            environment
                .retain(|(name, _)| name != LAUNCH_COMMAND_ENV && name != LAUNCH_VM_ARGUMENTS_ENV);
            environment.push((LAUNCH_COMMAND_ENV.into(), guest_command));
            environment.push((LAUNCH_VM_ARGUMENTS_ENV.into(), vm_arguments.join(" ")));
        }
    };
    let mut linked = None;
    if tls_cert.is_some() != tls_key.is_some() {
        return Err("--tls-cert and --tls-key must be specified together".into());
    }
    let tls_paths = tls_cert.as_deref().zip(tls_key.as_deref());
    if handler.is_some() && max_locales.is_some() {
        return Err("--max-locales requires a binary Servlet deployment".into());
    }
    if handler.is_some() && context_path.is_some() {
        return Err("--context-path requires a binary Servlet deployment".into());
    }
    if let Some(handler) = handler {
        if !preloads.is_empty() {
            return Err("--module for serve requires a split Servlet deployment".into());
        }
        if tls_paths.is_some() {
            return Err("--tls-cert and --tls-key require a binary Servlet deployment".into());
        }
        if https_redirect.is_some() {
            return Err("--https-redirect-origin requires a binary Servlet deployment".into());
        }
        if realm.is_some() {
            return Err("--realm requires a Servlet deployment".into());
        }
        let java = read(&module)?;
        let bytes =
            javawc::wasm::http_component(&java, &handler).map_err(|error| error.to_string())?;
        launch_properties(
            javawc::wasm::uses_vm_launch_properties(&bytes),
            &mut environment,
        );
        if imports_embedded_runtime(&bytes) {
            return serve_embedded(
                &bytes,
                Default::default(),
                addr.as_deref(),
                context_path.as_deref().unwrap_or_default(),
                max_locales,
                &directories,
                &environment,
                None,
                None,
                None,
                open_cache().as_ref(),
            )
            .map(|()| ExitCode::SUCCESS);
        }
        linked = Some(
            Temporary::create(&bytes)
                .map_err(|error| format!("unable to create HTTP component: {error}"))?,
        );
    } else if action == "serve" {
        let bytes = read(&module)?;
        if let Some(entry) = browser::entry(&bytes).map_err(|e| e.to_string())? {
            if !preloads.is_empty() || max_locales.is_some() || context_path.is_some()
                || tls_paths.is_some() || https_redirect.is_some() || realm.is_some()
            {
                return Err("browser display does not support Servlet, TLS or split-module options".into());
            }
            launch_properties(javawc::wasm::uses_vm_launch_properties(&bytes), &mut environment);
            let cache = open_cache();
            return browser::serve(
                bytes, module, entry, addr.as_deref(), directories, environment, cache,
            ).map(|()| ExitCode::SUCCESS).map_err(|e| format!("browser display: {e:#}"));
        }
        let libraries =
            split::Libraries::open(&bytes, &module, &preloads).map_err(|e| format!("{e:#}"))?;
        if !preloads.is_empty() && libraries.is_empty() {
            return Err("--module for serve requires a split deployment".into());
        }
        let core = javawc::wasm::binary_servlet_component_core(&bytes);
        launch_properties(
            javawc::wasm::uses_vm_launch_properties(core.unwrap_or(&bytes)),
            &mut environment,
        );
        let binary = core.is_some() || binary_servlet::routes(&bytes).is_some();
        if !binary && max_locales.is_some() {
            return Err("--max-locales requires a binary Servlet deployment".into());
        }
        if !binary && context_path.is_some() {
            return Err("--context-path requires a binary Servlet deployment".into());
        }
        if !binary && tls_paths.is_some() {
            return Err("--tls-cert and --tls-key require a binary Servlet deployment".into());
        }
        if !binary && https_redirect.is_some() {
            return Err("--https-redirect-origin requires a binary Servlet deployment".into());
        }
        if binary || javawc::wasm::is_servlet_component(&bytes) {
            return serve_embedded(
                &bytes,
                libraries,
                addr.as_deref(),
                context_path.as_deref().unwrap_or_default(),
                max_locales,
                &directories,
                &environment,
                realm.as_deref(),
                https_redirect,
                tls_paths,
                open_cache().as_ref(),
            )
            .map(|()| ExitCode::SUCCESS);
        }
        if realm.is_some() {
            return Err("--realm requires a Servlet deployment".into());
        }
        if imports_embedded_runtime(&bytes) {
            return serve_embedded(
                &bytes,
                Default::default(),
                addr.as_deref(),
                context_path.as_deref().unwrap_or_default(),
                max_locales,
                &directories,
                &environment,
                None,
                None,
                None,
                open_cache().as_ref(),
            )
            .map(|()| ExitCode::SUCCESS);
        }
    } else if is_component(&module)? {
        let mut app = read(&module)?;
        let shared = javawc::wasm::is_shared_component(&app);
        let needs_linking = shared || !preloads.is_empty();
        if needs_linking {
            let dependencies = preloads
                .iter()
                .map(|(name, path, _)| Ok((name.as_str(), read(path)?)))
                .collect::<Result<Vec<_>, String>>()?;
            let dependencies: Vec<_> = dependencies
                .iter()
                .map(|(name, bytes)| (*name, bytes.as_slice()))
                .collect();
            app = if shared {
                javawc::wasm::link_shared_components(&app, &dependencies)
            } else {
                javawc::wasm::link_components(&app, &dependencies)
            }
            .map_err(|error| error.to_string())?;
        }
        launch_properties(
            javawc::wasm::uses_vm_launch_properties(&app),
            &mut environment,
        );
        if imports_embedded_runtime(&app) || javawc::wasm::uses_thread_scheduler(&app) {
            return embedded_status(component_host::run(
                &app,
                &module,
                invoke.as_deref(),
                &trailing,
                &directories,
                &environment,
                open_cache().as_ref(),
            ));
        }
        if imports_interface(&app, "wasi:http/outgoing-handler@") {
            command.arg("-S").arg("http=y");
        }
        if needs_linking {
            linked = Some(
                Temporary::create(&app)
                    .map_err(|error| format!("unable to create linked component: {error}"))?,
            );
        }
    } else {
        let core = read(&module)?;
        if browser::entry(&core).map_err(|e| e.to_string())?.is_some() {
            browser::headless(&mut environment, true);
        }
        let mut inputs = core_host::Preloads::new(&preloads);
        let (needs_runtime, needs_launch_properties) = inputs.inspect(&core);
        launch_properties(needs_launch_properties, &mut environment);
        if needs_runtime {
            return embedded_status(core_host::run(
                &core,
                &module,
                invoke.as_deref(),
                &trailing,
                &directories,
                &environment,
                &processes,
                inputs,
                open_cache().as_ref(),
            ));
        }
        if invoke.is_some() && external.is_none() {
            embedded_invoke = Some(core);
        }
        for (_, _, spec) in &preloads {
            command.arg("--preload").arg(spec);
        }
    }

    if !processes.programs.is_empty() {
        return Err("--allow-process requires an embedded Java archive command".into());
    }
    // Prefix relative filenames so even a leading '-' can't be read as a
    // Wasmtime option, and leave all guest arguments after the input path.
    if let Some(addr) = addr {
        // The external Wasmtime CLI uses --addr for JavaWC's --listen.
        command.arg("--addr").arg(addr);
    }
    for (name, value) in &environment {
        command.arg("--env").arg(format!("{name}={value}"));
    }
    let module = linked
        .as_ref()
        .map_or(module.as_path(), |artifact| artifact.0.as_path());
    let module = if module.is_relative() {
        PathBuf::from(".").join(module)
    } else {
        module.to_path_buf()
    };
    let status = match command.arg(&module).args(&trailing).status() {
        Ok(status) => status,
        Err(error) => {
            if error.kind() == std::io::ErrorKind::NotFound
                && let Some(core) = embedded_invoke
            {
                return embedded_status(core_host::run(
                    &core,
                    &module,
                    invoke.as_deref(),
                    &trailing,
                    &directories,
                    &environment,
                    &processes,
                    core_host::Preloads::new(&preloads),
                    open_cache().as_ref(),
                ));
            }
            return Err(format!(
                "unable to run {}: {error}",
                executable.to_string_lossy()
            ));
        }
    };
    if status.success() {
        return Ok(ExitCode::SUCCESS);
    }
    if action == "run"
        && let Some(code) = status.code()
    {
        return Ok(ExitCode::from(code as u8));
    }
    Err(format!("Wasmtime {action} failed with {status}"))
}

fn embedded_status(result: anyhow::Result<()>) -> Result<ExitCode, String> {
    match result {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(error) => match error.downcast_ref::<wasmtime_wasi::I32Exit>() {
            Some(exit) => Ok(ExitCode::from(exit.0 as u8)),
            None => Err(format!("Wasmtime run failed: {error:#}")),
        },
    }
}

fn engine(scheduler: bool) -> anyhow::Result<wasmtime::Engine> {
    archive_engine(scheduler, false)
}

fn archive_engine(scheduler: bool, java_traces: bool) -> anyhow::Result<wasmtime::Engine> {
    let mut config = wasmtime::Config::new();
    config.wasm_gc(true);
    config.collector(wasmtime::Collector::Copying);
    if scheduler {
        config.wasm_stack_switching(true);
    }
    if java_traces {
        // The Java depth counts visible frames, excluding generated Wasm helpers.
        config.wasm_backtrace_max_frames(std::num::NonZeroUsize::new(4096));
    }
    wasmtime::Engine::new(&config).map_err(Into::into)
}

pub(super) fn is_listen_option(option: &str) -> bool {
    option == "--listen" || option.starts_with("--listen=")
}

fn parse_listen(
    option: &str,
    args: &mut impl Iterator<Item = OsString>,
    addr: &mut Option<OsString>,
) -> Result<(), String> {
    if addr.is_some() {
        return Err("specify --listen only once".into());
    }
    let value = option
        .strip_prefix("--listen=")
        .map(OsString::from)
        .or_else(|| args.next());
    *addr = Some(
        value
            .filter(|s| !s.is_empty() && !s.as_encoded_bytes().starts_with(b"-"))
            .ok_or("--listen requires an address")?,
    );
    Ok(())
}

fn parse_max_locales(value: Option<std::ffi::OsString>) -> Result<i32, String> {
    value.and_then(|count| count.into_string().ok()?.parse::<i32>().ok())
        .filter(|&count| count >= -1)
        .ok_or_else(|| "--max-locales requires a non-negative integer or -1".into())
}

fn serve_embedded(
    bytes: &[u8],
    libraries: split::Libraries,
    addr: Option<&OsStr>,
    context_path: &str,
    max_locales: Option<i32>,
    directories: &[(PathBuf, String)],
    environment: &[(String, String)],
    realm: Option<&Path>,
    https_redirect: Option<servlet_transport::HttpsRedirect>,
    tls_paths: Option<(&Path, &Path)>,
    cache: Option<&aot_cache::Cache>,
) -> Result<(), String> {
    let addr = addr.unwrap_or_else(|| OsStr::new("0.0.0.0:8080"));
    let addr = addr.to_str().ok_or("serve address must be UTF-8")?;
    let realm = realm
        .map(servlet_realm::Realm::read)
        .transpose()
        .map_err(|error| format!("{error:#}"))?
        .unwrap_or_default();
    let tls = tls_paths
        .map(|(certificate, key)| servlet_tls::Tls::load(certificate, key))
        .transpose()
        .map_err(|error| format!("{error:#}"))?;
    servlet_host::serve(
        bytes,
        libraries,
        addr,
        context_path,
        max_locales,
        directories,
        environment,
        realm,
        https_redirect,
        tls,
        cache,
    )
    .map_err(|error| format!("Wasmtime serve failed: {error:#}"))
}

fn imports_interface(app: &[u8], prefix: &str) -> bool {
    use wasmparser::{Parser, Payload};

    let mut depth = 0;
    for payload in Parser::new(0).parse_all(app).map_while(Result::ok) {
        match payload {
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) if depth != 0 => depth -= 1,
            Payload::ComponentImportSection(section) if depth == 0 => {
                if section
                    .into_iter()
                    .flatten()
                    .any(|import| import.name.name.starts_with(prefix))
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn imports_embedded_runtime(app: &[u8]) -> bool {
    imports_interface(app, http_host::ROUTING)
        || imports_interface(app, unix_filesystem::COMPONENT_INTERFACE)
        || imports_interface(app, heap::COMPONENT_INTERFACE)
        || imports_interface(app, heap::COMPONENT_INTERFACE_WITH_MEMORY_LIMITS)
        || imports_interface(app, network::COMPONENT_INTERFACE)
        || imports_interface(app, network::HOSTNAME_INTERFACE)
        || imports_interface(app, network::LOOKUP_INTERFACE)
        || imports_interface(app, network::REACHABILITY_INTERFACE)
        || imports_interface(app, network::INTERFACES_INTERFACE)
        || imports_interface(app, network::INTERFACE_PROPERTIES)
        || imports_interface(app, network::PORT_RANGE_INTERFACE)
        || imports_interface(app, network::DNS_CONFIGURATION_INTERFACE)
        || imports_interface(app, network::SYSTEM_PROXY_INTERFACE)
        || imports_interface(app, datagrams::INTERFACE)
        || imports_interface(app, datagrams::DISPATCH_INTERFACE)
        || imports_interface(app, datagrams::selector::INTERFACE)
        || imports_interface(app, datagrams::pipe::INTERFACE)
        || imports_interface(app, datagrams::inherited::INTERFACE)
        || imports_interface(app, datagrams::tcp::INTERFACE)
        || imports_interface(app, datagrams::options::INTERFACE)
        || imports_interface(app, datagrams::native_tcp::INTERFACE)
        || imports_interface(app, datagrams::multicast::INTERFACE)
        || imports_interface(app, datagrams::unix_domain::INTERFACE)
        || imports_interface(app, native_memory::COMPONENT_INTERFACE)
        || imports_interface(app, native_memory::MAPPED_INTERFACE)
        || imports_interface(app, native_memory::METRICS_INTERFACE)
        || imports_interface(app, native_memory::PERF_INTERFACE)
        || imports_interface(app, container_metrics::COMPONENT_INTERFACE)
        || imports_interface(app, native_memory::FILE_MAPPING_INTERFACE)
        || imports_interface(app, file_channel::INTERFACE)
        || imports_interface(app, file_channel::direct::INTERFACE)
        || imports_interface(app, file_channel::copy::INTERFACE)
        || imports_interface(app, file_locks::INTERFACE)
        || imports_interface(app, timezone::COMPONENT_INTERFACE)
        || imports_interface(app, checksum::COMPONENT_INTERFACE)
        || imports_interface(app, zip_stream::COMPONENT_INTERFACE)
        || imports_interface(app, terminal_echo::COMPONENT_INTERFACE)
        || imports_interface(app, javawc::wasm::signals::INTERFACE)
        || javawc::wasm::foreign_upcalls::used(app)
}

fn is_component(path: &Path) -> Result<bool, String> {
    let mut file = fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut header = [0; 8];
    file.read_exact(&mut header)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(header == [0, b'a', b's', b'm', 0x0d, 0, 1, 0])
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

struct Temporary(PathBuf);

impl Temporary {
    fn create(bytes: &[u8]) -> std::io::Result<Self> {
        for attempt in 0.. {
            let path =
                std::env::temp_dir().join(format!("javawc-{}-{attempt}.wasm", std::process::id()));
            let mut file = match fs::File::create_new(&path) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            };
            let artifact = Self(path);
            file.write_all(bytes)?;
            return Ok(artifact);
        }
        unreachable!()
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

use javawc::java::{
    JavaVersion,
    binary_archive::{
        BOOT_PROPERTIES, BinaryArchive, ENABLE_MULTI_RELEASE, JAR_VERSION, Kind, ModuleOptions, ModulePathJar,
    },
};
mod cli_config;
mod runtime_cli;

use javawc::wasm::{
    binary_servlet_component, compile_binary_command_with_namespace, compile_binary_entry,
    compile_binary_web_archive,
};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
Usage: javawc-cli compile [--java-version 8|11|17|21|25] [--enable-preview] [--keep-assertions] [--enable-opentelemetry | --disable-opentelemetry] [--no-javax-to-jakarta] [--module-path PATHS | --entry 'Class.method(I)I' | --servlet CLASS | --applet-class=CLASS | --main-class=CLASS] [--cdi-xml-alternatives] [--wasi-http-component] [--split-jar [NAME=]PATTERN]... [--split-report FILE] [--lifetime-report FILE] <app.jar|app.war> [-o <file.wasm>]
       javawc-cli native [--java-version 8|11|17|21|25] [--keep-class PATTERN]... [--servlet CLASS] <app.jar|app.war> [-o <executable>]
       javawc-cli inspect [--resolve-class-path] [--java-version 8|11|17|21|25] <file.jar|file.war>
       javawc-cli run [--no-aot-cache] [-Dkey=value] [--env NAME=VALUE] [--dir HOST[::GUEST]] [--invoke EXPORT] [--module NAME=PATH] <file.wasm> [-- args...]
       javawc-cli run [--no-aot-cache] [--java-version 8|11|17|21|25] [--enable-preview] [--keep-assertions] [--enable-opentelemetry | --disable-opentelemetry] [--no-javax-to-jakarta] [--module-path PATHS] <app.jar|app.war> [-- args...]
       javawc-cli serve [--module NAME=PATH] [--no-aot-cache] [-Dkey=value] [--env NAME=VALUE] [--dir HOST[::GUEST]] [--listen ADDRESS] [--handler EXPORT] [--context-path PATH] [--max-locales COUNT] [--realm PATH] <deployment.wasm>

Use -Djdk.util.jar.version=N or -Djdk.util.jar.enableMultiRelease=false to select a multi-release JAR view.
Use -Dloader.config.location=LOCATION to select Spring Boot PropertiesLauncher settings.
Use -Djava.system.class.loader=CLASS when compiling or directly running an executable JAR.
For Java 8, -Djava.ext.dirs=PATHS includes extension archives when compiling or running a JAR or WAR.
Use --config FILE to load command options from jwc.config.json.
With --main-class or --applet-class, use run for headless execution or serve for a browser display.
Use --keep-assertions to preserve Java assertions during archive conversion.
For native, --keep-class matches Java binary names. Use * within a segment or ** across packages.
Runtime assertion switches are -ea[:SELECTOR], -da[:SELECTOR], -esa, and -dsa.
Module launch options are --add-modules, --add-reads, --add-exports, --add-opens, and --enable-native-access.
Servlet components produced by --wasi-http-component require the JavaWC Servlet runtime.
Package JVM class files in a JAR or WAR before running archive commands.";

fn show_help(text: &str) -> Result<ExitCode, String> {
    // A filter such as grep -q can close its end before the last line.
    match writeln!(io::stdout().lock(), "{text}") {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error.to_string()),
        _ => Ok(ExitCode::SUCCESS),
    }
}

fn run(args: impl Iterator<Item = OsString>) -> Result<ExitCode, String> {
    let mut args = cli_config::expand(args)?.into_iter().peekable();
    if args.next_if_eq("inspect").is_some() {
        return inspect_archive(args);
    }
    if let Some(action) = args
        .peek()
        .and_then(|arg| arg.to_str())
        .filter(|arg| matches!(*arg, "run" | "serve"))
        .map(str::to_owned)
    {
        args.next();
        return runtime_cli::run(&action, args);
    }
    let native = args.next_if_eq("native").is_some();
    if !native {
        args.next_if_eq("compile");
    }
    let action = if native { "native" } else { "compile" };
    let mut keep_classes = Vec::new();
    let mut version = JavaVersion::default();
    let mut preview = false;
    let mut keep_assertions = false;
    let mut opentelemetry = None;
    let mut cdi_xml_alternatives = false;
    let mut remap_javax = true;
    let mut output = None;
    let mut specs = Vec::new();
    let mut report = None;
    let mut lifetime_path = None;
    let mut binary_entry = None;
    let mut module_path = None;
    let mut extension_dirs = None;
    let mut launch_properties = std::collections::HashMap::new();
    let mut module_options = ModuleOptions::default();
    let mut path = None;
    let mut selection = None;
    let mut servlet = None;
    let mut wasi_http_component = false;
    let mut read_options = true;

    while let Some(arg) = args.next() {
        match (read_options, arg.to_str()) {
            (true, Some("--help" | "-h")) => return show_help(USAGE),
            (true, Some("--")) => read_options = false,
            (true, Some("--java-version")) => {
                version = args
                    .next()
                    .as_deref()
                    .and_then(|value| value.to_str())
                    .ok_or("--java-version requires a release number")?
                    .parse()?;
            }
            (true, Some("--keep-class")) if native => keep_classes.push(
                args.next()
                    .and_then(|s| s.into_string().ok())
                    .ok_or("--keep-class requires a Java class pattern")?,
            ),
            (
                true,
                Some("--entry" | "--split-jar" | "--split-report" | "--wasi-http-component" | "--lifetime-report"),
            ) if native => {
                return Err(format!("{} is not supported by native", arg.to_string_lossy()));
            }
            (true, Some("--split-jar")) => specs.push(
                args.next()
                    .and_then(|s| s.into_string().ok())
                    .ok_or("--split-jar requires [NAME=]PATTERN")?,
            ),
            (true, Some("--lifetime-report")) if lifetime_path.is_none() => {
                lifetime_path = Some(PathBuf::from(
                    args.next().ok_or("--lifetime-report requires a path")?,
                ))
            }
            (true, Some("--split-report")) if report.is_none() => {
                report = Some(PathBuf::from(
                    args.next().ok_or("--split-report requires a path")?,
                ))
            }
            (true, Some("-o" | "--output")) => {
                if output.is_some() {
                    return Err("expected one output path".into());
                }
                output = Some(PathBuf::from(
                    args.next().ok_or("--output requires a file path")?,
                ));
            }
            (true, Some("--entry")) => {
                if binary_entry.is_some() {
                    return Err("expected one bytecode entry point".into());
                }
                binary_entry = Some(
                    args.next()
                        .and_then(|value| value.into_string().ok())
                        .ok_or("--entry requires a method with a JVM descriptor")?,
                );
            }
            (true, Some(option)) if !native && runtime_cli::browser::selector(option).is_some() => {
                if selection.is_some() {
                    return Err("specify only one of --applet-class and --main-class".into());
                }
                selection = Some(runtime_cli::browser::parse(option, &mut args)?);
            }
            (true, Some("--servlet")) => {
                if servlet.is_some() {
                    return Err("expected one Servlet class".into());
                }
                servlet = Some(
                    args.next()
                        .and_then(|value| value.into_string().ok())
                        .ok_or("--servlet requires a Java class name")?,
                );
            }
            (true, Some(option)) if archive_property(option).is_some() => {
                let (name, value) = archive_property(option).unwrap();
                launch_properties.insert(name.to_owned(), value.to_owned());
            }
            (true, Some(option)) if option.starts_with("-Djava.system.class.loader=") => {
                let (_, value) = option.split_once('=').unwrap();
                launch_properties.insert("java.system.class.loader".to_string(), value.to_string());
            }
            (true, Some(option)) if option.starts_with("-Djava.ext.dirs=") => {
                extension_dirs = option.strip_prefix("-Djava.ext.dirs=").map(str::to_owned);
            }
            (true, Some("--module-path")) if module_path.is_none() => {
                module_path = Some(args.next().ok_or("--module-path requires a path list")?);
            }
            (true, Some(option)) if is_module_option(option) => {
                read_module_option(option, &mut module_options, &mut args)?;
            }
            (true, Some("--cdi-xml-alternatives")) => cdi_xml_alternatives = true,
            (true, Some("--enable-opentelemetry")) => opentelemetry = Some(true),
            (true, Some("--disable-opentelemetry")) => opentelemetry = Some(false),
            (true, Some("--keep-assertions")) => keep_assertions = true,
            (true, Some("--enable-preview")) => preview = true,
            (true, Some("--wasi-http-component")) => wasi_http_component = true,
            (true, Some("--javax-to-jakarta")) => remap_javax = true,
            (true, Some("--no-javax-to-jakarta")) => remap_javax = false,
            (true, Some(option)) if option.starts_with('-') => {
                return Err(format!("unknown option {option}"));
            }
            _ if path.is_none() => path = Some(PathBuf::from(arg)),
            _ => return Err(format!("{action} expects one JAR or WAR file")),
        }
    }

    if binary_entry.is_some() && servlet.is_some() {
        return Err("--entry and --servlet select different entry points".into());
    }
    if module_path.is_some() && (binary_entry.is_some() || servlet.is_some()) {
        return Err("--module-path requires a modular command entry point".into());
    }
    let path = path.ok_or(USAGE)?;
    let war = archive_kind(&path).ok_or_else(|| {
        format!(
            "{}: {action} expects a JAR or WAR containing compiled classes",
            path.display()
        )
    })?;
    let output = output.unwrap_or_else(|| {
        path.with_extension(if native {
            std::env::consts::EXE_EXTENSION
        } else {
            "wasm"
        })
    });
    if path == output
        || fs::canonicalize(&output)
            .is_ok_and(|resolved| fs::canonicalize(&path).is_ok_and(|input| resolved == input))
    {
        let kind = if native { "executable" } else { "Wasm" };
        return Err(format!("the {kind} output path must differ from the input archive"));
    }
    let context = |error: anyhow::Error| format!("{}: {error:#}", path.display());
    let input = fs::File::open(&path).map_err(|error| context(error.into()))?;
    let mut archive = BinaryArchive::open_deployment(
        input,
        version,
        war,
        launch_properties,
        &Default::default(),
        module_path.is_none().then_some(path.as_path()),
    )
    .map_err(context)?;
    if selection.is_some()
        && (archive.kind() != Kind::Jar
            || servlet.is_some()
            || binary_entry.is_some()
            || module_path.is_some()
            || !specs.is_empty())
    {
        return Err("--applet-class and --main-class require a plain JAR without --servlet, --entry, --module-path or --split-jar".into());
    }
    if !war && selection.is_none() {
        archive.require_jar_main().map_err(context)?;
    }
    if let Some(dirs) = extension_dirs {
        archive.install_extensions(&dirs).map_err(context)?;
    }
    archive.keep_assertions = keep_assertions;
    archive.opentelemetry = opentelemetry.unwrap_or(false);
    configure_modules(
        &mut archive,
        &path,
        module_path.as_deref(),
        version,
        preview,
        remap_javax,
        module_options,
    )
    .map_err(context)?;
    let web_archive = archive.kind() == Kind::War
        && archive.main_class().is_none()
        && archive.start_class().is_none();
    let binary_servlet = binary_entry.is_none() && (servlet.is_some() || web_archive);
    if cdi_xml_alternatives && !binary_servlet {
        return Err("--cdi-xml-alternatives requires a binary Servlet deployment".into());
    }
    archive.cdi_xml_alternatives = cdi_xml_alternatives;
    if wasi_http_component && !binary_servlet {
        return Err("--wasi-http-component requires a binary Servlet deployment".into());
    }
    if native {
        javawc::wasm::select_native_classes(&mut archive, &keep_classes, version, remap_javax)
            .map_err(context)?;
    }
    let plan = if specs.is_empty() {
        if report.is_some() {
            return Err("--split-report requires --split-jar".into());
        }
        None
    } else {
        if wasi_http_component {
            return Err("--split-jar requires core Wasm output".into());
        }
        Some(javawc::wasm::split::Plan::select(&archive, &specs).map_err(context)?)
    };
    let compile = || {
        if let Some(entry) = selection.as_deref() {
            javawc::wasm::compile_binary_browser(archive, version, preview, remap_javax, entry)
        } else if let Some(entry) = binary_entry.as_deref() {
            compile_binary_entry(archive, version, preview, entry, remap_javax)
        } else if binary_servlet {
            compile_binary_web_archive(archive, version, preview, servlet.as_deref(), remap_javax)
        } else {
            compile_binary_command_with_namespace(archive, version, preview, remap_javax)
        }
    };
    if let Some(file) = &lifetime_path {
        let resolve = |p: &Path| -> Result<PathBuf, String> {
            let path = std::path::absolute(p).map_err(|e| context(e.into()))?;
            if let Ok(full) = fs::canonicalize(&path) {
                return Ok(full);
            }
            let directory = path.parent().ok_or("missing output directory")?;
            Ok(fs::canonicalize(directory)
                .map_err(|e| format!("{}: {e}", directory.display()))?
                .join(path.file_name().ok_or("missing output filename")?))
        };
        let key = resolve(file)?;
        if file.is_dir() || key == resolve(&path)? || key == resolve(&output)? {
            return Err("--lifetime-report must differ from the archive and Wasm output".into());
        }
    }
    let mut lifetime_data = None;
    let compile = || {
        if lifetime_path.is_some() {
            let (result, data) = javawc::wasm::lifetime::collect(compile);
            lifetime_data = Some(data);
            result
        } else {
            compile()
        }
    };
    let mut wasm = if let Some(plan) = plan {
        let result = plan.compile(compile).map_err(context)?;
        let directory = output.with_extension("libs");
        let files = result
            .manifest
            .modules
            .iter()
            .map(|m| directory.join(format!("{}.wasm", m.name)))
            .collect::<Vec<_>>();
        if directory == output {
            return Err("split output cannot use the .libs extension".into());
        }
        fs::create_dir_all(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
        // Resolve parent aliases before writing any file, including a report
        // that may refer to the input via a different relative path.
        let mut destinations = std::collections::HashSet::new();
        for file in [&path, &output]
            .into_iter()
            .chain(&files)
            .chain(&report)
            .chain(&lifetime_path)
        {
            let absolute = std::path::absolute(file).map_err(|e| context(e.into()))?;
            let parent = absolute.parent().ok_or("missing output directory")?;
            let key = fs::canonicalize(parent)
                .map_err(|e| format!("{}: {e}", parent.display()))?
                .join(absolute.file_name().ok_or("missing output filename")?);
            if file.is_dir() || !destinations.insert(key) {
                return Err(format!(
                    "invalid or conflicting split destination: {}",
                    file.display()
                ));
            }
        }
        for (file, bytes) in files.iter().zip(&result.libraries) {
            write_wasm(file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        if let Some(file) = report {
            let json =
                serde_json::to_vec_pretty(&result.manifest).map_err(|e| context(e.into()))?;
            write_wasm(&file, &json).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        result.main
    } else {
        compile().map_err(context)?
    };
    if native {
        runtime_cli::native::build(&wasm, binary_servlet, &output).map_err(context)?;
        return Ok(ExitCode::SUCCESS);
    }
    if wasi_http_component {
        wasm = binary_servlet_component(&wasm).map_err(|error| context(error.into()))?;
    }
    if let (Some(file), Some(data)) = (lifetime_path, lifetime_data) {
        let json = serde_json::to_vec_pretty(&data).map_err(|e| context(e.into()))?;
        write_wasm(&file, &json).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    write_wasm(&output, &wasm).map_err(|error| format!("{}: {error}", output.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn is_module_option(argument: &str) -> bool {
    ModuleOptions::recognizes(
        argument
            .split_once('=')
            .map_or(argument, |(option, _)| option),
    )
}

fn read_module_option(
    argument: &str,
    options: &mut ModuleOptions,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<(), String> {
    let owned_value;
    let (option, value) = if let Some((option, value)) = argument.split_once('=') {
        (option, value)
    } else {
        owned_value = args
            .next()
            .and_then(|value| value.into_string().ok())
            .ok_or_else(|| format!("{argument} requires a UTF-8 argument"))?;
        (argument, owned_value.as_str())
    };
    options
        .add(option, value)
        .map_err(|error| error.to_string())
}

fn configure_modules(
    archive: &mut BinaryArchive<fs::File>,
    application: &Path,
    module_path: Option<&OsStr>,
    version: JavaVersion,
    preview: bool,
    remap: bool,
    options: ModuleOptions,
) -> anyhow::Result<()> {
    use anyhow::Context;

    let Some(paths) = module_path else {
        for warning in archive.configure_class_path_modules(version, options)? {
            eprintln!("WARNING: {warning}");
        }
        return Ok(());
    };
    let mut jars = Vec::new();
    for (path_entry, path) in env::split_paths(paths)
        .enumerate()
        .filter(|(_, path)| !path.as_os_str().is_empty())
    {
        let metadata = match fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
        };
        if metadata.is_dir() {
            let mut files = fs::read_dir(&path)?
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<io::Result<Vec<_>>>()?;
            files.retain(|file| archive_kind(file) == Some(false) && file.is_file());
            files.sort_unstable();
            jars.extend(files.into_iter().map(|file| (path_entry, file)));
        } else {
            anyhow::ensure!(
                archive_kind(&path) == Some(false),
                "expected a module JAR at {}",
                path.display()
            );
            jars.push((path_entry, path));
        }
    }
    let application_file = application
        .file_name()
        .context("missing application JAR name")?;
    let application_path = fs::canonicalize(application)?;
    let jars = jars.into_iter().filter_map(|(path_entry, path)| {
        let jar = fs::canonicalize(&path).and_then(|resolved| {
            if resolved == application_path && path.file_name() == Some(application_file) {
                return Ok(None);
            }
            let bytes = fs::read(&path)?;
            Ok(Some(ModulePathJar {
                path_entry,
                path: path.to_string_lossy().into_owned(),
                bytes,
            }))
        });
        jar.with_context(|| format!("reading {}", path.display()))
            .transpose()
    });
    let warnings = archive.resolve_module_launch(
        &application_file.to_string_lossy(),
        jars,
        version,
        preview,
        remap,
        options,
    )?;
    for warning in warnings {
        eprintln!("WARNING: {warning}");
    }
    Ok(())
}

fn archive_property(option: &str) -> Option<(&str, &str)> {
    let (name, value) = option.strip_prefix("-D")?.split_once('=')?;
    (matches!(name, JAR_VERSION | ENABLE_MULTI_RELEASE) || BOOT_PROPERTIES.contains(&name))
        .then_some((name, value))
}

fn archive_kind(path: &Path) -> Option<bool> {
    let extension = path.extension()?;
    if extension.eq_ignore_ascii_case("war") {
        Some(true)
    } else if extension.eq_ignore_ascii_case("jar") {
        Some(false)
    } else {
        None
    }
}

fn inspect_archive(mut args: impl Iterator<Item = OsString>) -> Result<ExitCode, String> {
    let mut version = JavaVersion::default();
    let mut path = None;
    let mut resolve = false;
    let mut launch_properties = std::collections::HashMap::new();
    let mut read_options = true;
    while let Some(arg) = args.next() {
        match (read_options, arg.to_str()) {
            (true, Some("--help" | "-h")) => return show_help(USAGE),
            (true, Some("--")) => read_options = false,
            (true, Some(option)) if archive_property(option).is_some() => {
                let (name, value) = archive_property(option).unwrap();
                launch_properties.insert(name.to_owned(), value.to_owned());
            }
            (true, Some("--resolve-class-path")) => resolve = true,
            (true, Some("--java-version")) => {
                version = args
                    .next()
                    .as_deref()
                    .and_then(|value| value.to_str())
                    .ok_or("--java-version requires a release number")?
                    .parse()?;
            }
            (true, Some(option)) if option.starts_with('-') => {
                return Err(format!("unknown option {option}"));
            }
            _ if path.is_none() => path = Some(PathBuf::from(arg)),
            _ => return Err("inspect expects one JAR or WAR file".into()),
        }
    }
    let path = path.ok_or("inspect expects a JAR or WAR file")?;
    let war = archive_kind(&path).ok_or("inspect expects a JAR or WAR file")?;
    let context = |error: &dyn std::fmt::Display| format!("{}: {error:#}", path.display());
    let file = fs::File::open(&path).map_err(|error| context(&error))?;
    let mut archive = if resolve {
        BinaryArchive::open_deployment(
            file,
            version,
            war,
            launch_properties,
            &Default::default(),
            Some(&path),
        )
    } else {
        BinaryArchive::open_with_properties(file, version, war, launch_properties)
    }
    .map_err(|error| context(&error))?;
    let mut report = format!("{}\n", archive.kind());
    use std::fmt::Write as _;
    for (name, value) in [
        ("Main-Class", archive.main_class()),
        ("Start-Class", archive.start_class()),
    ] {
        if let Some(value) = value {
            writeln!(report, "{name}: {value}").unwrap();
        }
    }
    if !archive.manifest_class_path().is_empty() {
        writeln!(
            report,
            "Class-Path: {}",
            archive.manifest_class_path().join(" ")
        )
        .unwrap();
    }
    let order: Vec<_> = if resolve {
        archive.class_unit_order().collect()
    } else {
        archive.unit_order().collect()
    };
    for unit_id in order {
        let unit = &archive.units()[unit_id];
        let classes: Vec<_> = unit
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| entry.is_class().then_some(index))
            .collect();
        write!(
            report,
            "{:?} {}: {} classes, {} resources",
            unit.scope,
            unit.path,
            classes.len(),
            unit.entries
                .iter()
                .filter(|entry| !entry.is_class() && !entry.name.ends_with('/'))
                .count()
        )
        .unwrap();
        let versions = classes
            .into_iter()
            .map(|entry| {
                let version = archive.class_version(unit_id, entry)?;
                Ok::<_, anyhow::Error>((version.major, version.minor))
            })
            .collect::<Result<std::collections::BTreeSet<_>, _>>()
            .map_err(|error| context(&error))?;
        if !versions.is_empty() {
            let versions: Vec<_> = versions
                .into_iter()
                .map(|(major, minor)| format!("{major}.{minor}"))
                .collect();
            write!(report, " (classfile {})", versions.join(", ")).unwrap();
        }
        writeln!(report).unwrap();
    }
    if resolve {
        let index = archive.class_index();
        for (name, candidates) in index.duplicates() {
            writeln!(
                report,
                "Class path candidates for {}",
                name.replace('/', ".")
            )
            .unwrap();
            for &(unit, entry) in candidates {
                let unit = &archive.units()[unit];
                writeln!(
                    report,
                    "  {:?} {} ({})",
                    unit.scope, unit.path, unit.entries[entry].archive_name
                )
                .unwrap();
            }
        }
    }
    print!("{report}");
    Ok(ExitCode::SUCCESS)
}

fn write_wasm(output: &Path, wasm: &[u8]) -> io::Result<()> {
    let directory = output.parent().unwrap_or_else(|| Path::new("."));
    for attempt in 0.. {
        let temporary = directory.join(format!(".javawc-{}-{attempt}.tmp", std::process::id()));
        let mut file = match fs::File::create_new(&temporary) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        let written = file.write_all(wasm);
        drop(file);
        let result = written.and_then(|()| fs::rename(&temporary, output));
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        return result;
    }
    unreachable!()
}

fn main() -> ExitCode {
    match run(env::args_os().skip(1)) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_rejects_inputs_outside_jar_and_war() {
        for name in ["Example.java", "Example.class", "src.zip"] {
            let arguments = ["compile", name].into_iter().map(OsString::from);
            let error = run(arguments).unwrap_err();
            assert!(error.contains("compile expects a JAR or WAR"), "{error}");
        }
    }
}

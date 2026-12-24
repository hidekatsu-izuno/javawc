use super::{Target, component, incremental, resolver};
use crate::cli_config::{Config, config_path, defaults};
use anyhow::{Context, Result, ensure};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

pub(crate) fn build(args: impl Iterator<Item = OsString>) -> Result<ExitCode, String> {
    let mut args = args.peekable();
    let mut path = None;
    let mut offline = false;
    let mut locked = false;
    let mut targets = Vec::new();
    let mut extras = Extras::default();
    while let Some(arg) = args.next() {
        if let Some(file) = config_path(&arg, &mut args)? {
            if path.replace(file).is_some() {
                return Err("specify --config only once".into());
            }
        } else if arg == "--target" || arg.to_string_lossy().starts_with("--target=") {
            let name = if arg == "--target" {
                args.next().ok_or("--target needs a stage")?
            } else {
                OsString::from(&arg.to_string_lossy()[9..])
            };
            targets.push(match name.to_str() {
                Some("compile") => Target::Compile,
                Some("jar") => Target::Jar,
                Some("wasm") => Target::Wasm,
                Some("aot" | "aot-cache") => Target::Aot,
                Some("native") => Target::Native,
                _ => return Err(format!("unknown build target {}", name.to_string_lossy())),
            });
        } else if arg == "--with-sources" {
            extras.sources = true;
        } else if arg == "--with-javadoc" {
            extras.javadoc = true;
        } else if arg == "--offline" {
            offline = true
        } else if arg == "--locked" {
            locked = true
        } else if arg == "--help" || arg == "-h" {
            return crate::show_help(
                "Usage: unjw build [--config FILE] [--target compile|jar|wasm|aot|native]... [--with-sources] [--with-javadoc] [--offline] [--locked]",
            );
        } else {
            return Err(format!(
                "unsupported build argument: {}",
                arg.to_string_lossy()
            ));
        }
    }
    let file = path.unwrap_or_else(super::default_config);
    execute(&file, locked, offline, targets, extras)
        .map_err(|e| format!("{}: {e:#}", file.display()))?;
    Ok(ExitCode::SUCCESS)
}

pub(super) fn sources(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for child in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let child = child?;
        let kind = child.file_type()?;
        if kind.is_dir() {
            sources(&child.path(), files)?
        } else if kind.is_file() && child.path().extension().is_some_and(|s| s == "java") {
            files.push(child.path())
        }
    }
    Ok(())
}

pub(super) fn tool(command: &mut Command) -> Result<()> {
    run_tool(command, false)
}

fn run_tool(command: &mut Command, stderr: bool) -> Result<()> {
    let name = command.get_program().to_owned();
    if stderr {
        eprintln!("Running {}", name.to_string_lossy());
    } else {
        println!("Running {}", name.to_string_lossy());
    }
    let status = command
        .status()
        .with_context(|| format!("starting {} (a JDK is required)", name.to_string_lossy()))?;
    ensure!(
        status.success(),
        "{} failed with {status}",
        name.to_string_lossy()
    );
    Ok(())
}

pub(super) fn resolve_release(options: &[OsString]) -> Result<(String, bool)> {
    let mut release = "25";
    let mut preview = false;
    let mut args = options.iter();
    while let Some(option) = args.next() {
        let flag = option.to_str().unwrap();
        match flag {
            "--java-version" => release = args.next().unwrap().to_str().unwrap(),
            "--enable-preview" => preview = true,
            "-o" | "--output" => {
                anyhow::bail!("use build.outputDir to set the project output directory")
            }
            _ if super::super::kind("compile", flag).is_some_and(|k| k.takes_value(flag)) => {
                args.next();
            }
            _ => {}
        }
    }
    ensure!(
        matches!(release, "8" | "11" | "17" | "21" | "25"),
        "invalid Java release {release}"
    );
    Ok((release.to_owned(), preview))
}

pub(super) fn validate_compile_options(options: &[String]) -> Result<()> {
    ensure!(
        !options.iter().any(|s| matches!(
            s.as_str(),
            "-d" | "-s"
                | "-classpath"
                | "-cp"
                | "--class-path"
                | "-processor"
                | "-processorpath"
                | "--processor-path"
                | "--processor-module-path"
        ) || s.starts_with("-proc:")
            || s.starts_with("--processor-path=")
            || s.starts_with("--class-path=")),
        "build manages compiler output, classpath and annotation processing"
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compile_java(
    files: &[PathBuf],
    classpath: &[PathBuf],
    compile_options: &[String],
    processor_path: Option<&OsStr>,
    processors: &[String],
    release: &str,
    preview: bool,
    cache: Option<&Path>,
    work: &Path,
    classes_dir: PathBuf,
    generated_dir: PathBuf,
    stderr: bool,
) -> Result<PathBuf> {
    let key = match cache {
        Some(_) if processor_path.is_none() => {
            incremental::key(files, classpath, compile_options, release, preview)?
        }
        _ => None,
    };
    let mut classes = classes_dir;
    fs::create_dir(&classes)?;
    let mut javac = compiler(work)?;
    if !compile_options.iter().any(|s| {
        s == "--release"
            || s.starts_with("--release=")
            || matches!(s.as_str(), "-source" | "--source" | "-target" | "--target")
    }) {
        javac.args(["--release", release]);
    }
    if !compile_options.iter().any(|s| s == "-encoding") {
        javac.args(["-encoding", "UTF-8"]);
    }
    validate_compile_options(compile_options)?;
    javac.args(compile_options).arg("-d").arg(&classes);
    if let Some(path) = processor_path {
        fs::create_dir(&generated_dir)?;
        javac
            .arg("-processorpath")
            .arg(path)
            .arg("-processor")
            .arg(processors.join(","))
            .arg("-s")
            .arg(&generated_dir);
    } else {
        javac.arg("-proc:none");
    }
    if preview && !compile_options.iter().any(|s| s == "--enable-preview") {
        javac.arg("--enable-preview");
    }
    // An empty class path must not implicitly include the caller's directory.
    javac.arg("-classpath").arg(if classpath.is_empty() {
        classes.clone().into_os_string()
    } else {
        env::join_paths(classpath)?
    });
    if let (Some(cache), Some(key)) = (cache, key.as_deref())
        && incremental::reuse(cache, key)
    {
        classes = cache.join("classes");
        if stderr {
            eprintln!("Reusing compiled classes {}", classes.display());
        } else {
            println!("Reusing compiled classes {}", classes.display());
        }
    } else {
        run_tool(javac.args(files), stderr)?;
        if let (Some(cache), Some(key)) = (cache, key.as_deref()) {
            classes = incremental::save(cache, work, &classes, key)?;
        }
    }
    Ok(classes)
}

pub(super) fn stage_runtime_libs(
    deps: &[PathBuf],
    lib_dir: &Path,
    prefix: &str,
) -> Result<Vec<String>> {
    if deps.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(lib_dir)?;
    let mut entries = Vec::with_capacity(deps.len());
    for (index, file) in deps.iter().enumerate() {
        // Preserve the Maven filename for --split-jar selectors. Different
        // groups may publish artifacts with the same basename.
        let dir = lib_dir.join(index.to_string());
        fs::create_dir_all(&dir)?;
        let name = file.file_name().unwrap().to_string_lossy();
        let mut staged = tempfile::NamedTempFile::new_in(&dir)?;
        std::io::copy(&mut fs::File::open(file)?, &mut staged)?;
        staged.persist(dir.join(name.as_ref()))?;
        entries.push(format!("{prefix}/{index}/{name}"));
    }
    Ok(entries)
}

pub(super) fn write_manifest_classpath(manifest: &mut fs::File, entries: &[String]) -> Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let mut full = String::from("Class-Path:");
    for entry in entries {
        full.push(' ');
        full.push_str(entry);
    }
    let mut rest = full.as_str();
    let mut limit = 70;
    while rest.len() > limit {
        let mut split = limit;
        while !rest.is_char_boundary(split) {
            split -= 1;
        }
        writeln!(manifest, "{}", &rest[..split])?;
        write!(manifest, " ")?;
        rest = &rest[split..];
        limit = 69;
    }
    writeln!(manifest, "{rest}")?;
    Ok(())
}

pub(super) fn pack_jar(
    staged: &Path,
    manifest: &Path,
    jar_options: &[String],
    classes: &Path,
    resources: &Path,
    stderr: bool,
) -> Result<()> {
    let mut pack = Command::new("jar");
    pack.args(["--create", "--file"])
        .arg(staged)
        .arg("--manifest")
        .arg(manifest)
        .arg("--date=1980-01-01T00:00:02Z")
        .args(jar_options)
        .arg("-C")
        .arg(classes)
        .arg(".");
    if resources.is_dir() {
        pack.arg("-C").arg(resources).arg(".");
    }
    run_tool(&mut pack, stderr)
}

pub(super) fn aot_directory(options: &[String]) -> Result<Option<PathBuf>> {
    match options {
        [] => Ok(None),
        [flag, path] if flag == "--aot-cache-dir" => Ok(Some(PathBuf::from(path))),
        _ => anyhow::bail!("expected --aot-cache-dir PATH in aot"),
    }
}

fn execute(
    file: &Path,
    locked: bool,
    offline: bool,
    requested: Vec<Target>,
    mut extras: Extras,
) -> Result<()> {
    let root = env::current_dir()?
        .join(file)
        .parent()
        .context("missing project directory")?
        .to_path_buf();
    let mut cfg = Config::parse(&fs::read(file)?).map_err(anyhow::Error::msg)?;
    cfg.jar.retain(|option| {
        match option.as_str() {
            "--with-sources" => extras.sources = true,
            "--with-javadoc" => extras.javadoc = true,
            _ => return true,
        }
        false
    });
    let project = cfg.project.context("missing project")?;
    ensure!(component(&project.name), "invalid project name");
    let options = defaults("compile", cfg.wasm, &Default::default()).map_err(anyhow::Error::msg)?;
    let (release, preview) = resolve_release(&options)?;
    let release = release.as_str();
    let implicit = requested.is_empty() && cfg.build.targets.is_none();
    let targets = if requested.is_empty() {
        cfg.build.targets.unwrap_or_else(|| vec![Target::Aot])
    } else {
        requested
    };
    ensure!(!targets.is_empty(), "build.targets must not be empty");
    let mut files = vec![];
    sources(&root.join("src/main/java"), &mut files)?;
    files.sort();
    ensure!(!files.is_empty(), "no Java sources in src/main/java");
    let (application, tools, processors) =
        super::build_dependencies(cfg.dependencies, cfg.dev_dependencies)?;
    let processor_path = if tools.0.is_empty() {
        None
    } else {
        let libs = resolver::resolve(
            &root,
            cfg.build.repositories.clone(),
            tools,
            &cfg.management,
            "unjw.processors.lock",
            locked,
            offline,
        )?;
        ensure!(!libs.runtime.is_empty(), "empty annotation processor path");
        Some(env::join_paths(libs.runtime)?)
    };
    let deps = resolver::resolve(
        &root,
        cfg.build.repositories,
        application,
        &cfg.management,
        "unjw.lock",
        locked,
        offline,
    )?;
    let out = root.join(cfg.build.output_dir.unwrap_or_else(|| "build".into()));
    fs::create_dir_all(&out)?;
    let work = tempfile::tempdir_in(&out)?;
    let compile_only = targets.iter().all(|t| *t == Target::Compile);
    let cache = out.join(".unjw-compile");
    let classes = compile_java(
        &files,
        &deps.compile,
        &cfg.compile,
        processor_path.as_deref(),
        &processors,
        release,
        preview,
        (!compile_only).then_some(cache.as_path()),
        work.path(),
        work.path().join("classes"),
        work.path().join("generated"),
        false,
    )?;
    if compile_only {
        let destination = out.join("classes");
        if destination.exists() {
            ensure!(
                destination.join(".unjw-classes").is_file(),
                "{} already exists and was not created by unjw",
                destination.display()
            );
            fs::rename(&destination, work.path().join("old"))?;
        }
        fs::write(classes.join(".unjw-classes"), b"")?;
        fs::rename(&classes, &destination)?;
        println!("Classes {}", destination.display());
        return Ok(());
    }
    let mut manifest = fs::File::create(work.path().join("manifest"))?;
    writeln!(manifest, "Manifest-Version: 1.0")?;
    if let Some(main) = project.main_class {
        ensure!(super::class_name(&main), "invalid project.mainClass");
        ensure!(
            classes
                .join(format!("{}.class", main.replace('.', "/")))
                .is_file(),
            "missing main class {main}"
        );
        writeln!(manifest, "Main-Class: {main}")?;
    }
    let entries = stage_runtime_libs(&deps.runtime, &out.join("lib"), "lib")?;
    write_manifest_classpath(&mut manifest, &entries)?;
    drop(manifest);
    let jar = out.join(format!("{}.jar", project.name));
    let staged = work.path().join("app.jar");
    pack_jar(
        &staged,
        &work.path().join("manifest"),
        &cfg.jar,
        &classes,
        &root.join("src/main/resources"),
        false,
    )?;
    let mut attachments = Vec::new();
    if extras.sources || extras.javadoc {
        let generated = work.path().join("generated");
        if generated.is_dir() {
            sources(&generated, &mut files)?;
        }
        let src = root.join("src/main/java");
        if extras.sources {
            let tree = work.path().join("sources");
            for file in &files {
                let relative = file
                    .strip_prefix(&src)
                    .or_else(|_| file.strip_prefix(&generated))?;
                let copy = tree.join(relative);
                fs::create_dir_all(copy.parent().unwrap())?;
                fs::copy(file, copy)?;
            }
            attachments.push(attachment(work.path(), &tree, "sources")?);
        }
        if extras.javadoc {
            let doc = work.path().join("javadoc");
            let encoding = cfg
                .compile
                .windows(2)
                .find(|v| v[0] == "-encoding")
                .map_or("UTF-8", |v| v[1].as_str());
            let classpath = env::join_paths(std::iter::once(&classes).chain(&deps.compile))?;
            let mut javadoc = Command::new("javadoc");
            javadoc
                .args([
                    "-quiet",
                    "-notimestamp",
                    "--release",
                    release,
                    "-encoding",
                    encoding,
                    "-docencoding",
                    "UTF-8",
                    "-classpath",
                ])
                .arg(classpath)
                .arg("-d")
                .arg(&doc);
            if preview {
                javadoc.arg("--enable-preview");
            }
            tool(javadoc.args(&files))?;
            attachments.push(attachment(work.path(), &doc, "javadoc")?);
        }
    }
    fs::rename(staged, &jar)?;
    for (classifier, path) in attachments {
        let file = out.join(format!("{}-{classifier}.jar", project.name));
        fs::rename(path, &file)?;
        println!("JAR {}", file.display());
    }
    println!("JAR {}", jar.display());
    if targets
        .iter()
        .any(|t| matches!(t, Target::Wasm | Target::Aot | Target::Native))
    {
        let wasm = jar.with_extension("wasm");
        let with_aot = options.iter().any(|s| s == "--with-aot");
        let mut args = options;
        if with_aot && !args.iter().any(|s| s == "--aot-cache-dir") {
            args.extend(cfg.aot.iter().map(OsString::from));
        }
        args.extend([
            OsString::from("-o"),
            wasm.clone().into_os_string(),
            OsString::from("--"),
            jar.into_os_string(),
        ]);
        let status =
            crate::compile_archive("wasm", args.into_iter(), &[]).map_err(anyhow::Error::msg)?;
        ensure!(status == ExitCode::SUCCESS, "Wasm compilation failed");
        println!("Wasm {}", wasm.display());
        if targets.contains(&Target::Aot) && !with_aot {
            match precompile(&wasm, &cfg.aot) {
                Err(e) if implicit && !cfg!(target_os = "linux") => {
                    eprintln!("AOT skipped: {e}")
                }
                result => result?,
            }
        }
        if targets.contains(&Target::Native) {
            let options =
                defaults("native", cfg.native, &Default::default()).map_err(anyhow::Error::msg)?;
            ensure!(options.len() <= 2, "expected one native output path");
            let output = crate::build_native(&wasm, options.get(1).map(PathBuf::from))
                .map_err(anyhow::Error::msg)?;
            println!("Native {}", output.display());
        }
    }
    Ok(())
}

fn compiler(directory: &Path) -> Result<Command> {
    let source = directory.join("ProjectCompiler.java");
    fs::write(&source, include_bytes!("ProjectCompiler.java"))?;
    let mut java = Command::new("java");
    java.arg(source);
    Ok(java)
}

fn explicit(args: impl Iterator<Item = OsString>) -> Result<(Config, Vec<OsString>), String> {
    let mut file = None;
    let mut rest = vec![];
    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        if let Some(path) = config_path(&arg, &mut args)? {
            if file.replace(path).is_some() {
                return Err("specify --config only once".into());
            }
        } else {
            rest.push(arg);
        }
    }
    let config = if let Some(path) = file {
        Config::parse(&fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?)?
    } else {
        Config::default()
    };
    Ok((config, rest))
}

pub(crate) fn compile_sources(args: impl Iterator<Item = OsString>) -> Result<ExitCode, String> {
    let (cfg, rest) = explicit(args)?;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let status = compiler(dir.path())
        .map_err(|e| e.to_string())?
        .args(cfg.compile)
        .args(rest)
        .status()
        .map_err(|e| format!("starting JavaCompiler: {e}"))?;
    Ok(ExitCode::from(
        status
            .code()
            .and_then(|n| u8::try_from(n).ok())
            .unwrap_or(1),
    ))
}

fn precompile(wasm: &Path, options: &[String]) -> Result<()> {
    let directory = aot_directory(options)?;
    crate::runtime_cli::project::precompile(wasm, directory.as_deref())
}

pub(crate) fn aot(args: impl Iterator<Item = OsString>) -> Result<ExitCode, String> {
    let (cfg, args) = explicit(args)?;
    let mut args = args.into_iter();
    let mut file = None;
    let mut directory = None;
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            return crate::show_help("Usage: unjw aot [--aot-cache-dir PATH] file.wasm");
        }
        if arg == "--aot-cache-dir" {
            directory = Some(PathBuf::from(args.next().ok_or("missing cache directory")?));
        } else if file.replace(PathBuf::from(arg)).is_some() {
            return Err("expected one Wasm file".into());
        }
    }
    let file = file.ok_or("expected one Wasm file")?;
    if let Some(dir) = directory {
        crate::runtime_cli::project::precompile(&file, Some(&dir))
    } else {
        precompile(&file, &cfg.aot)
    }
    .map_err(|e| format!("{}: {e:#}", file.display()))?;
    Ok(ExitCode::SUCCESS)
}

#[derive(Default)]
struct Extras {
    sources: bool,
    javadoc: bool,
}

fn attachment(
    work: &Path,
    tree: &Path,
    classifier: &'static str,
) -> Result<(&'static str, PathBuf)> {
    let file = work.join(format!("{classifier}.jar"));
    tool(
        Command::new("jar")
            .args(["--create", "--file"])
            .arg(&file)
            .args(["--date=1980-01-01T00:00:02Z", "-C"])
            .arg(tree)
            .arg("."),
    )?;
    Ok((classifier, file))
}

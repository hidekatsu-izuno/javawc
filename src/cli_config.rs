//! Load CLI defaults only on explicit request. Keep positional arguments,
//! guest arguments and the choice of command under the caller's control.
use serde::Deserialize;
use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fs,
    path::PathBuf,
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    compile: Vec<String>,
    native: Vec<String>,
    inspect: Vec<String>,
    run: Vec<String>,
    serve: Vec<String>,
}

// Single source of truth for static CLI options and shared help lines.
const COMPILE: u8 = 1 << 0;
const NATIVE: u8 = 1 << 1;
const INSPECT: u8 = 1 << 2;
const RUN: u8 = 1 << 3;
const SERVE: u8 = 1 << 4;

const COMPILING: u8 = COMPILE | NATIVE;
const LAUNCHER: u8 = COMPILING | RUN;
const RUNTIME: u8 = RUN | SERVE;
const ARCHIVE_VERSIONED: u8 = COMPILE | NATIVE | INSPECT | RUN;

#[derive(Clone, Copy)]
enum Kind {
    Single(&'static str),
    Named(&'static str),
    Append,
    Flag,
}

struct OptionSpec {
    name: &'static str,
    actions: u8,
    kind: Kind,
}

const OPTIONS: &[OptionSpec] = &[
    OptionSpec { name: "--keep-class", actions: NATIVE, kind: Kind::Append },
    OptionSpec { name: "--cdi-xml-alternatives", actions: COMPILING, kind: Kind::Flag },
    OptionSpec { name: "--java-version", actions: ARCHIVE_VERSIONED, kind: Kind::Single("java-version") },
    OptionSpec { name: "--module-path", actions: LAUNCHER, kind: Kind::Single("module-path") },
    OptionSpec { name: "--enable-opentelemetry", actions: LAUNCHER, kind: Kind::Flag },
    OptionSpec { name: "--disable-opentelemetry", actions: LAUNCHER, kind: Kind::Flag },
    OptionSpec { name: "--enable-preview", actions: LAUNCHER, kind: Kind::Flag },
    OptionSpec { name: "--keep-assertions", actions: LAUNCHER, kind: Kind::Flag },
    OptionSpec { name: "--javax-to-jakarta", actions: LAUNCHER, kind: Kind::Flag },
    OptionSpec { name: "--no-javax-to-jakarta", actions: LAUNCHER, kind: Kind::Flag },
    OptionSpec { name: "-o", actions: COMPILING, kind: Kind::Single("output") },
    OptionSpec { name: "--output", actions: COMPILING, kind: Kind::Single("output") },
    OptionSpec { name: "--servlet", actions: COMPILING, kind: Kind::Single("entrypoint") },
    OptionSpec { name: "--entry", actions: COMPILE, kind: Kind::Single("entrypoint") },
    OptionSpec { name: "--lifetime-report", actions: COMPILE, kind: Kind::Single("lifetime-report") },
    OptionSpec { name: "--split-report", actions: COMPILE, kind: Kind::Single("split-report") },
    OptionSpec { name: "--split-jar", actions: COMPILE, kind: Kind::Append },
    OptionSpec { name: "--wasi-http-component", actions: COMPILE, kind: Kind::Flag },
    OptionSpec { name: "--resolve-class-path", actions: INSPECT, kind: Kind::Flag },
    OptionSpec { name: "--invoke", actions: RUN, kind: Kind::Single("invoke") },
    OptionSpec { name: "--allow-process", actions: RUN, kind: Kind::Named("allow-process") },
    OptionSpec { name: "--module", actions: RUNTIME, kind: Kind::Named("module") },
    OptionSpec { name: "--env", actions: RUNTIME, kind: Kind::Named("env") },
    OptionSpec { name: "--dir", actions: RUNTIME, kind: Kind::Named("dir") },
    OptionSpec { name: "--no-aot-cache", actions: RUNTIME, kind: Kind::Flag },
    OptionSpec { name: "--handler", actions: SERVE, kind: Kind::Single("handler") },
    OptionSpec { name: "--max-locales", actions: SERVE, kind: Kind::Single("max-locales") },
    OptionSpec { name: "--context-path", actions: SERVE, kind: Kind::Single("context-path") },
    OptionSpec { name: "--realm", actions: SERVE, kind: Kind::Single("realm") },
    OptionSpec { name: "--https-redirect-origin", actions: SERVE, kind: Kind::Single("https-redirect-origin") },
    OptionSpec { name: "--tls-cert", actions: SERVE, kind: Kind::Single("tls-cert") },
    OptionSpec { name: "--tls-key", actions: SERVE, kind: Kind::Single("tls-key") },
];

const RUN_WASM_USAGE: &str = "javawc-cli run [--no-aot-cache] [-Dkey=value] [--env NAME=VALUE] [--dir HOST[::GUEST]] [--allow-process NAME=ABSOLUTE_PATH] [--invoke EXPORT] [--module NAME=PATH] <file.wasm> [-- args...]";
const RUN_ARCHIVE_USAGE: &str = "javawc-cli run [--no-aot-cache] [--java-version 8|11|17|21|25] [--enable-preview] [--keep-assertions] [--enable-opentelemetry | --disable-opentelemetry] [--javax-to-jakarta | --no-javax-to-jakarta] [--module-path PATHS] <app.jar|app.war> [-- args...]";
const SERVE_USAGE: &str = "javawc-cli serve [--module NAME=PATH] [--no-aot-cache] [-Dkey=value] [--env NAME=VALUE] [--dir HOST[::GUEST]] [--listen ADDRESS] [--handler EXPORT] [--context-path PATH] [--max-locales COUNT] [--realm PATH] [--https-redirect-origin https://HOST[:PORT]] [--tls-cert PEM_CHAIN --tls-key PEM_KEY] <deployment.wasm>";

pub(crate) fn usage() -> String {
    format!(
        "\
Usage: javawc-cli compile [--java-version 8|11|17|21|25] [--enable-preview] [--keep-assertions] [--enable-opentelemetry | --disable-opentelemetry] [--javax-to-jakarta | --no-javax-to-jakarta] [--module-path PATHS | --entry 'Class.method(I)I' | --servlet CLASS | --applet-class=CLASS | --main-class=CLASS] [--cdi-xml-alternatives] [--wasi-http-component] [--split-jar [NAME=]PATTERN]... [--split-report FILE] [--lifetime-report FILE] <app.jar|app.war> [-o | --output <file.wasm>]
       javawc-cli native [--java-version 8|11|17|21|25] [--keep-class PATTERN]... [--servlet CLASS] <app.jar|app.war> [-o | --output <executable>]
       javawc-cli inspect [--resolve-class-path] [--java-version 8|11|17|21|25] <file.jar|file.war>
       {RUN_WASM_USAGE}
       {RUN_ARCHIVE_USAGE}
       {SERVE_USAGE}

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
Package JVM class files in a JAR or WAR before running archive commands."
    )
}

pub(crate) fn runtime_help() -> String {
    format!(
        "\
Usage: {RUN_WASM_USAGE}
       {RUN_ARCHIVE_USAGE}
       {SERVE_USAGE}
Use --config FILE to load command options from jwc.config.json.
For --main-class and --applet-class artifacts, run is headless and serve provides the browser display.

Use --keep-assertions to retain Java assertions when running a JAR or WAR.
Assertion switches are -ea[:SELECTOR], -da[:SELECTOR], -esa, and -dsa.
Module launch options are --add-modules, --add-reads, --add-exports, --add-opens, and --enable-native-access.
For embedded run, --allow-process NAME=ABSOLUTE_PATH maps a Java command to a host executable.
Set JAVAWC_WASMTIME to select the external Wasmtime executable. Binary archive commands, Servlet, HTTP proxy, Unix filesystem, GC heap, native memory, network, and thread scheduler services use embedded Wasmtime. Core --invoke also uses embedded Wasmtime if the default executable is missing."
    )
}

fn action_mask(action: &str) -> u8 {
    match action {
        "compile" => COMPILE,
        "native" => NATIVE,
        "inspect" => INSPECT,
        "run" => RUN,
        "serve" => SERVE,
        _ => 0,
    }
}

fn kind(action: &str, name: &str) -> Option<Kind> {
    let mask = action_mask(action);
    if mask == 0 {
        return None;
    }
    if let Some(spec) = OPTIONS
        .iter()
        .find(|spec| (spec.actions & mask) != 0 && spec.name == name)
    {
        return Some(spec.kind);
    }
    use Kind::*;
    let runtime = (mask & RUNTIME) != 0;
    let compiling = (mask & COMPILING) != 0;
    let launcher = (mask & LAUNCHER) != 0;
    Some(match name {
        s if (compiling || mask == INSPECT) && crate::archive_property(s).is_some() => Flag,
        s if compiling
            && (s.starts_with("-Djava.ext.dirs=")
                || s.starts_with("-Djava.system.class.loader=")) =>
        {
            Flag
        }
        s if launcher && crate::is_module_option(s) => {
            if s.contains('=') {
                Flag
            } else {
                Append
            }
        }
        s if mask == COMPILE && crate::runtime_cli::browser::selector(s).is_some() => {
            Single("entrypoint")
        }
        s if runtime && (s.starts_with("-D") || crate::runtime_cli::is_assertion_switch(s)) => Flag,
        s if mask == SERVE && crate::runtime_cli::is_listen_option(s) => Single("listen"),
        _ => return None,
    })
}

type Key = (&'static str, String);

impl Kind {
    fn takes_value(&self, option: &str) -> bool {
        !matches!(self, Self::Flag) && !option.contains('=')
    }

    fn key(&self, option: &str, value: Option<&str>) -> Option<Key> {
        let (group, key) = match self {
            Self::Single(group) => (*group, ""),
            Self::Named("dir") => {
                let path = value?;
                (
                    "dir",
                    path.split_once("::").map_or(path, |(_, guest)| guest),
                )
            }
            Self::Named(group) => (*group, value?.split_once('=')?.0),
            Self::Flag
                if matches!(option, "--enable-opentelemetry" | "--disable-opentelemetry") =>
            {
                ("opentelemetry", "")
            }
            Self::Flag if option.starts_with("-D") => ("property", option[2..].split('=').next()?),
            _ => return None,
        };
        Some((group, key.to_owned()))
    }
}

fn defaults(
    action: &str,
    tokens: Vec<String>,
    overrides: &HashSet<Key>,
) -> Result<Vec<OsString>, String> {
    let mut tokens = tokens.into_iter();
    let mut result = Vec::new();
    while let Some(option) = tokens.next() {
        let spec = kind(action, &option)
            .ok_or_else(|| format!("{action}: expected a supported option, got {option:?}"))?;
        let value = if spec.takes_value(&option) {
            Some(
                tokens
                    .next()
                    .ok_or_else(|| format!("{action}: {option} requires a value"))?,
            )
        } else {
            None
        };
        if option.contains('\0') || value.as_ref().is_some_and(|s| s.contains('\0')) {
            return Err(format!("{action}: NUL in option or value"));
        }
        if spec
            .key(&option, value.as_deref())
            .is_some_and(|key| overrides.contains(&key))
        {
            continue;
        }
        result.push(option.into());
        result.extend(value.map(OsString::from));
    }
    Ok(result)
}

fn config_path(
    arg: &OsStr,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<Option<PathBuf>, String> {
    let path = if arg == "--config" {
        args.next().ok_or("--config requires a file path")?
    } else if let Some(path) = arg.to_str().and_then(|s| s.strip_prefix("--config=")) {
        path.into()
    } else {
        return Ok(None);
    };
    if path.is_empty() || path == "--" {
        return Err("--config requires a file path".into());
    }
    Ok(Some(path.into()))
}

pub(super) fn expand(args: impl Iterator<Item = OsString>) -> Result<Vec<OsString>, String> {
    let args: Vec<_> = args.collect();
    let is_config = |arg: &OsString| {
        arg == "--config" || arg.to_str().is_some_and(|s| s.starts_with("--config="))
    };
    if !args.iter().any(is_config) {
        return Ok(args);
    }
    let mut args = args.into_iter().peekable();
    let mut path = None;
    if let Some(first) = args.next_if(is_config) {
        path = config_path(&first, &mut args)?;
    }
    let action = match args.peek().and_then(|s| s.to_str()) {
        Some("compile" | "native" | "inspect" | "run" | "serve") => {
            args.next().unwrap().into_string().unwrap()
        }
        _ => "compile".to_owned(),
    };
    let mut cli = Vec::new();
    let mut overrides = HashSet::new();
    while let Some(arg) = args.next() {
        if arg == "--" {
            cli.push(arg);
            cli.extend(args);
            break;
        }
        if let Some(file) = config_path(&arg, &mut args)? {
            if path.replace(file).is_some() {
                return Err("specify --config only once".into());
            }
            continue;
        }
        if let Some(name) = arg.to_str()
            && let Some(spec) = kind(&action, name)
        {
            let value = if spec.takes_value(name) {
                args.next()
            } else {
                None
            };
            if let Some(key) = spec.key(name, value.as_deref().and_then(OsStr::to_str)) {
                overrides.insert(key);
            }
            cli.push(arg);
            cli.extend(value);
        } else {
            cli.push(arg);
        }
    }
    let mut result = vec![OsString::from(&action)];
    if let Some(path) = path {
        let load = || -> Result<Vec<OsString>, String> {
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
                return Err("expected a JSON object".into());
            }
            let cfg: Config = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let mut selected = Vec::new();
            for (command, tokens) in [
                ("compile", cfg.compile),
                ("native", cfg.native),
                ("inspect", cfg.inspect),
                ("run", cfg.run),
                ("serve", cfg.serve),
            ] {
                let options = defaults(command, tokens, &overrides)?;
                if command == action {
                    selected = options;
                }
            }
            Ok(selected)
        };
        result.extend(load().map_err(|e| format!("{}: {e}", path.display()))?);
    }
    result.extend(cli);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_token_as_data_does_not_load_a_file() {
        for argv in [
            vec!["run", "app.wasm", "--", "--config", "missing"],
            vec!["compile", "-o", "--config", "app.jar"],
            vec!["run", "--invoke", "--config=missing", "app.wasm"],
        ] {
            assert_eq!(expand(argv.iter().map(OsString::from)).unwrap(), argv);
        }
    }

    #[test]
    fn missing_and_duplicate_config_paths_fail() {
        for argv in [
            vec!["run", "--config"],
            vec!["--config=", "run"],
            vec!["--config", "a", "serve", "--config=b"],
        ] {
            assert!(
                expand(argv.into_iter().map(OsString::from))
                    .unwrap_err()
                    .contains("--config")
            );
        }
    }

    #[test]
    fn serve_overrides_match_guest_paths_and_module_names() {
        let tokens = [
            "--listen",
            "localhost:8080",
            "--dir",
            "a::/data",
            "--dir",
            "b::/other",
            "--module",
            "lib=old.wasm",
            "--module",
            "second=keep.wasm",
            "-ea",
        ];
        let overrides = HashSet::from([
            ("listen", String::new()),
            ("dir", "/data".into()),
            ("module", "lib".into()),
        ]);
        assert_eq!(
            defaults("serve", tokens.map(String::from).into(), &overrides).unwrap(),
            ["--dir", "b::/other", "--module", "second=keep.wasm", "-ea"]
        );
    }

    #[test]
    fn all_declared_options_appear_in_help_and_resolve_for_permitted_actions() {
        let main_help = usage();
        let rt_help = runtime_help();
        for spec in OPTIONS {
            assert!(
                main_help.contains(spec.name),
                "main usage omits {}",
                spec.name
            );
            if (spec.actions & RUNTIME) != 0 {
                assert!(
                    rt_help.contains(spec.name),
                    "runtime help omits {}",
                    spec.name
                );
            }
            for (action, bit) in [
                ("compile", COMPILE),
                ("native", NATIVE),
                ("inspect", INSPECT),
                ("run", RUN),
                ("serve", SERVE),
            ] {
                assert_eq!(
                    kind(action, spec.name).is_some(),
                    (spec.actions & bit) != 0,
                    "mismatch for {action} {}",
                    spec.name
                );
            }
        }
    }
}

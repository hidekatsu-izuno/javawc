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

// Names of single-valued options are also their override keys.
enum Kind {
    Single(&'static str),
    Named(&'static str),
    Append,
    Flag,
}

fn kind(action: &str, name: &str) -> Option<Kind> {
    use Kind::*;
    let runtime = matches!(action, "run" | "serve");
    let compiling = matches!(action, "compile" | "native");
    let launcher = action == "run" || compiling;
    Some(match name {
        "--keep-class" if action == "native" => Append,
        "--cdi-xml-alternatives" if compiling => Flag,
        "--java-version" if action != "serve" => Single("java-version"),
        s if (compiling || action == "inspect") && crate::archive_property(s).is_some() => Flag,
        s if compiling
            && (s.starts_with("-Djava.ext.dirs=")
                || s.starts_with("-Djava.system.class.loader=")) =>
        {
            Flag
        }
        "--module-path" if launcher => Single("module-path"),
        "--enable-opentelemetry" | "--disable-opentelemetry" if launcher => Flag,
        "--enable-preview"
        | "--keep-assertions"
        | "--javax-to-jakarta"
        | "--no-javax-to-jakarta"
            if launcher =>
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
        "-o" | "--output" if compiling => Single("output"),
        "--servlet" if compiling => Single("entrypoint"),
        s if action == "compile" && crate::runtime_cli::browser::selector(s).is_some() => Single("entrypoint"),
        "--entry" if action == "compile" => Single("entrypoint"),
        "--lifetime-report" if action == "compile" => Single("lifetime-report"),
        "--split-report" if action == "compile" => Single("split-report"),
        "--split-jar" if action == "compile" => Append,
        "--wasi-http-component" if action == "compile" => Flag,
        "--resolve-class-path" if action == "inspect" => Flag,
        "--invoke" if action == "run" => Single("invoke"),
        "--allow-process" if action == "run" => Named("allow-process"),
        "--module" if runtime => Named("module"),
        "--env" if runtime => Named("env"),
        "--dir" if runtime => Named("dir"),
        "--no-aot-cache" if runtime => Flag,
        s if runtime && (s.starts_with("-D") || crate::runtime_cli::is_assertion_switch(s)) => Flag,
        s if action == "serve" && crate::runtime_cli::is_listen_option(s) => Single("listen"),
        "--handler" if action == "serve" => Single("handler"),
        "--max-locales" if action == "serve" => Single("max-locales"),
        "--context-path" if action == "serve" => Single("context-path"),
        "--realm" if action == "serve" => Single("realm"),
        "--https-redirect-origin" if action == "serve" => Single("https-redirect-origin"),
        "--tls-cert" if action == "serve" => Single("tls-cert"),
        "--tls-key" if action == "serve" => Single("tls-key"),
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
}

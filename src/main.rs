use javawc::java::{JavaVersion, ParseOptions, parse};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "Usage: javawc [--java-version 8|11|17|21|25] [--enable-preview] <file.java>";

fn run(mut args: impl Iterator<Item = OsString>) -> Result<(), String> {
    let mut options = ParseOptions::default();
    let mut path = None;
    let mut read_options = true;

    while let Some(arg) = args.next() {
        match (read_options, arg.to_str()) {
            (true, Some("--help" | "-h")) => {
                println!("{USAGE}");
                return Ok(());
            }
            (true, Some("--")) => read_options = false,
            (true, Some("--java-version")) => {
                options.version = args
                    .next()
                    .as_deref()
                    .and_then(|value| value.to_str())
                    .ok_or("--java-version requires a release number")?
                    .parse::<JavaVersion>()?;
            }
            (true, Some("--enable-preview")) => options.enable_preview = true,
            (true, Some(option)) if option.starts_with('-') => {
                return Err(format!("unknown option {option}"));
            }
            _ if path.is_none() => path = Some(PathBuf::from(arg)),
            _ => return Err("expected one Java source file".into()),
        }
    }

    if options.enable_preview && options.version != JavaVersion::Java25 {
        return Err("--enable-preview requires Java 25".into());
    }
    let path = path.ok_or(USAGE)?;
    let source =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse(&source, options).map_err(|error| format!("{}:{error}", path.display()))?;
    Ok(())
}

fn main() -> ExitCode {
    match run(env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

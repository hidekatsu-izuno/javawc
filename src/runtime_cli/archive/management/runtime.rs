//! Launcher information and monotonic lifetime for a Java deployment.

use std::time::Instant;

use javawc::wasm::archive_runtime::{Import, MODULE, management as abi};
use wasmtime::{Caller, Linker, Result, Rooted, StructRef};

use crate::runtime_cli::{current_time_millis, network};

use super::super::{
    Runtime, command_line,
    http::{GuestArray, char_array},
};

pub(in crate::runtime_cli::archive) struct Info {
    start_time: i64,
    start_instant: Instant,
    input_arguments: Vec<Vec<u16>>,
}

impl Default for Info {
    fn default() -> Self {
        Self {
            start_time: current_time_millis(),
            start_instant: Instant::now(),
            input_arguments: Vec::new(),
        }
    }
}

impl Info {
    pub(in crate::runtime_cli::archive) fn from_environment(
        environment: &[(String, String)],
    ) -> Self {
        let input_arguments = environment
            .iter()
            .rev()
            .find(|(key, _)| key == abi::RUNTIME_ARGUMENTS_ENV)
            .and_then(|(_, value)| serde_json::from_str::<Vec<String>>(value).ok())
            .unwrap_or_default()
            .iter()
            .map(|value| value.encode_utf16().collect())
            .collect();
        Self {
            input_arguments,
            ..Self::default()
        }
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::RuntimeManagementMetric.name(),
        move |mut caller: Caller<'_, T>, kind: i32| -> Result<i64> {
            let runtime = runtime(caller.data_mut());
            let info = &runtime.runtime_info;
            Ok(match kind {
                abi::RUNTIME_START_TIME => info.start_time,
                abi::RUNTIME_UPTIME => {
                    i64::try_from(info.start_instant.elapsed().as_millis()).unwrap_or(i64::MAX)
                }
                abi::RUNTIME_PID => i64::from(std::process::id()),
                abi::RUNTIME_COMPILATION_TIME => {
                    i64::try_from(runtime.compilation_time.as_millis()).unwrap_or(i64::MAX)
                }
                _ => wasmtime::bail!("unknown runtime management metric"),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RuntimeManagementName.name(),
        |mut caller: Caller<'_, T>, chars: GuestArray| {
            let host = network::local_hostname().unwrap_or_else(|| "localhost".into());
            let name = format!("{}@{host}", std::process::id());
            char_array(&mut caller, &chars, name.encode_utf16())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RuntimeInputArguments.name(),
        move |mut caller: Caller<'_, T>,
              values: GuestArray,
              chars: GuestArray,
              string: Rooted<StructRef>| {
            let arguments = runtime(caller.data_mut())
                .runtime_info
                .input_arguments
                .clone();
            command_line::strings(&mut caller, chars, values, string, arguments)
        },
    )?;
    Ok(())
}

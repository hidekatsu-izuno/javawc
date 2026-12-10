//! Archive host state for incremental Java stream tokenization.

use std::sync::Mutex;

use javawc::wasm::archive_runtime::{Import, MODULE, stream_tokenizer::Tokenizer};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, error::Context};

use super::http::{GuestArray, char_array};

type Handle = Rooted<ExternRef>;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::StreamTokenizerNew.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Mutex::new(Tokenizer::default())),
    )?;
    linker.func_wrap(
        MODULE,
        Import::StreamTokenizerSet.name(),
        |caller: Caller<'_, T>, token: Handle, operation: i32, low: i32, high: i32| -> Result<()> {
            state(&caller, &token)?
                .lock()
                .expect("stream tokenizer")
                .configure(operation, low, high);
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::StreamTokenizerNext.name(),
        |mut caller: Caller<'_, T>,
         token: Handle,
         begin: i32,
         unit: i32,
         current: i32,
         template: GuestArray| {
            let step = {
                let mut tokenizer = state(&caller, &token)?.lock().expect("stream tokenizer");
                if begin != 0 {
                    tokenizer.start(current)
                } else {
                    tokenizer.feed(unit)
                }
            };
            let output = step
                .text
                .map(|text| char_array(&mut caller, &template, text))
                .transpose()?;
            Ok((step.status, step.kind, step.number, output))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::StreamTokenizerInfo.name(),
        |caller: Caller<'_, T>, token: Handle, kind: i32| {
            let tokenizer = state(&caller, &token)?.lock().expect("stream tokenizer");
            Ok((tokenizer.line(), i32::from(tokenizer.is_quote(kind))))
        },
    )?;
    Ok(())
}

fn state<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a Mutex<Tokenizer>> {
    handle
        .data(caller)?
        .and_then(|value| value.downcast_ref())
        .context("invalid stream tokenizer")
}

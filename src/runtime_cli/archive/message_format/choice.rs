//! A ChoiceFormat owns its immutable compiled alternatives until applyPattern.
use super::{GuestArray, Handle, char_array, pattern::Choice, units};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, ExternRef, Linker, Result, error::Context};

fn choice<'a, T>(caller: &'a Caller<'_, T>, handle: &'a Handle) -> Result<&'a Choice> {
    handle
        .data(caller)?
        .and_then(|v| v.downcast_ref())
        .context("invalid ChoiceFormat handle")
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ChoiceCompile.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, release: i32| -> Result<_> {
            match Choice::compile(&units(&mut caller, &input)?, release) {
                Ok(program) => Ok((Some(ExternRef::new(&mut caller, program)?), None)),
                Err(error) => Ok((None, Some(char_array(&mut caller, &input, error.message)?))),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoicePattern.name(),
        |mut caller: Caller<'_, T>, handle: Handle, template: GuestArray| {
            let pattern = choice(&caller, &handle)?.pattern.clone();
            char_array(&mut caller, &template, pattern)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoiceRender.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         template: GuestArray,
         value: f64|
         -> Result<_> {
            let Some(text) = choice(&caller, &handle)?.select(value) else {
                return Ok(None);
            };
            let text = text.to_vec();
            Ok(Some(char_array(&mut caller, &template, text)?))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoiceParse.name(),
        |mut caller: Caller<'_, T>, handle: Handle, source: GuestArray, start: i32| -> Result<_> {
            let source = units(&mut caller, &source)?;
            let program = choice(&caller, &handle)?;
            Ok(source
                .get(start as usize..)
                .and_then(|s| program.parse(s))
                .map(|(value, n)| (value, start + n as i32))
                .unwrap_or((f64::NAN, start)))
        },
    )?;
    Ok(())
}

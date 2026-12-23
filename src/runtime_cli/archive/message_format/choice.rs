//! A ChoiceFormat owns its immutable compiled alternatives until applyPattern.
use super::{GuestArray, Handle, char_array, pattern::Choice, units};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, ExternRef, Linker, Result, error::Context};

fn choice<'a, T>(caller: &'a Caller<'_, T>, handle: &'a Handle) -> Result<&'a Choice> {
    crate::runtime_cli::archive::host_ref(caller, &handle, "invalid ChoiceFormat handle")
}

fn compile<T: 'static>(
    mut caller: Caller<'_, T>,
    input: GuestArray,
    release: i32,
) -> Result<(Option<Handle>, Option<GuestArray>, i32)> {
    match Choice::compile(&units(&mut caller, &input)?, release) {
        Ok(program) => Ok((Some(ExternRef::new(&mut caller, program)?), None, 0)),
        Err(error) => Ok((
            None,
            Some(char_array(&mut caller, &input, error.message)?),
            i32::from(error.status == super::pattern::Error::BAD_CHOICE_NUMBER),
        )),
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ChoiceFromArrays.name(),
        |mut caller: Caller<'_, T>,
         limits: GuestArray,
         labels: GuestArray,
         release: i32|
         -> Result<Handle> {
            let n = limits.len(&caller)?;
            wasmtime::ensure!(n == labels.len(&caller)?, "invalid choice arrays");
            let mut arms = Vec::with_capacity(n as usize);
            for i in 0..n {
                let limit = limits.get(&mut caller, i)?.unwrap_f64();
                let label = labels.get(&mut caller, i)?;
                let text = if label.anyref().flatten().is_some() {
                    super::locale::read_string(&mut caller, label)?
                } else {
                    "null".encode_utf16().collect()
                };
                arms.push((limit, text));
            }
            ExternRef::new(&mut caller, Choice::from_arms(arms, release))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoiceCount.name(),
        |caller: Caller<'_, T>, handle: Handle| -> Result<i32> {
            Ok(choice(&caller, &handle)?.arms.len() as i32)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoiceLimit.name(),
        |caller: Caller<'_, T>, handle: Handle, index: i32| -> Result<f64> {
            Ok(choice(&caller, &handle)?
                .arms
                .get(index as usize)
                .context("invalid choice index")?
                .0)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoiceLabel.name(),
        |mut caller: Caller<'_, T>, handle: Handle, index: i32, template: GuestArray| {
            let label = choice(&caller, &handle)?
                .arms
                .get(index as usize)
                .context("invalid choice index")?
                .1
                .clone();
            char_array(&mut caller, &template, label)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoiceEqual.name(),
        |caller: Caller<'_, T>, left: Handle, right: Handle| -> Result<i32> {
            let a = &choice(&caller, &left)?.arms;
            let b = &choice(&caller, &right)?.arms;
            Ok(i32::from(
                a.len() == b.len()
                    && a.iter().zip(b).all(|((x, s), (y, t))| {
                        (x.to_bits() == y.to_bits() || x.is_nan() && y.is_nan()) && s == t
                    }),
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ChoiceHash.name(),
        |caller: Caller<'_, T>, handle: Handle| -> Result<i32> {
            let arms = &choice(&caller, &handle)?.arms;
            let hash = arms.last().map_or(0, |(_, s)| {
                s.iter()
                    .fold(0i32, |h, &u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
            });
            Ok(hash ^ arms.len() as i32)
        },
    )?;
    linker.func_wrap(MODULE, Import::ChoiceCompileChecked.name(), compile::<T>)?;
    // Keep the original two-result import available for existing archives.
    linker.func_wrap(
        MODULE,
        Import::ChoiceCompile.name(),
        |caller: Caller<'_, T>, input: GuestArray, release: i32| -> Result<_> {
            let (program, message, _) = compile(caller, input, release)?;
            Ok((program, message))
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

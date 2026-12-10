//! DecimalFormat uses the same decimal pattern engine as MessageFormat.

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, ExternRef, Linker, Result, error::Context};

use super::{
    GuestArray, Handle, char_array, decimal_symbols,
    number::{Decimal, Number},
    units,
};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::DecimalFormatCompile.name(),
        |mut caller: Caller<'_, T>, input: GuestArray, symbols: Handle, default: i32| {
            let custom;
            let pattern = if default != 0 {
                decimal_symbols::number_pattern(&caller, &symbols)?
            } else {
                custom = String::from_utf16_lossy(&units(&mut caller, &input)?);
                &custom
            };
            match Decimal::compile(pattern) {
                Ok(decimal) => Ok((Some(ExternRef::new(&mut caller, decimal)?), None)),
                Err(error) => Ok((None, Some(char_array(&mut caller, &input, error.message)?))),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DecimalFormatRender.name(),
        |mut caller: Caller<'_, T>,
         reference: Handle,
         symbols: Handle,
         template: GuestArray,
         bits: i64,
         fractional: i32| {
            let symbols = decimal_symbols::format_symbols(&caller, &symbols)?;
            let decimal = reference
                .data(&caller)?
                .and_then(|state| state.downcast_ref::<Decimal>())
                .context("invalid DecimalFormat handle")?;
            let number = if fractional != 0 {
                Number::Float(f64::from_bits(bits as u64))
            } else {
                Number::Int(bits)
            };
            let text = decimal.format(&symbols, number);
            char_array(&mut caller, &template, text.encode_utf16())
        },
    )?;
    Ok(())
}

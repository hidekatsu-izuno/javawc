//! Mutable Java decimal symbols initialized from the release-specific locale data.

use std::sync::Mutex;

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, ExternRef, Linker, Result, error::Context};

use super::{GuestArray, Handle, Object, char_array, locale, number, units};

#[derive(Clone)]
struct DecimalSymbols {
    locale: [String; 4],
    release: i32,
    characters: [u16; 10],
    texts: [Option<Vec<u16>>; 5],
    defaults: &'static number::Symbols,
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::DecimalSymbolsNew.name(),
        |mut caller: Caller<'_, T>, locale: Object, release: i32| {
            let (locale, numbering) = locale::decimal_symbols_locale(&mut caller, &locale, release)?;
            let data = number::symbols(release, &locale);
            let symbols = DecimalSymbols {
                locale,
                release,
                defaults: data,
                characters: data.numbering_characters(numbering.as_deref()),
                texts: data.texts().map(|text| Some(text.encode_utf16().collect())),
            };
            ExternRef::new(&mut caller, Mutex::new(symbols))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DecimalSymbolsClone.name(),
        |mut caller: Caller<'_, T>, reference: Handle| {
            let symbols = state(&caller, &reference)?
                .lock()
                .expect("decimal symbols")
                .clone();
            ExternRef::new(&mut caller, Mutex::new(symbols))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DecimalSymbolsChar.name(),
        |caller: Caller<'_, T>, reference: Handle, key: i32, value: i32| {
            let mut symbols = state(&caller, &reference)?.lock().expect("decimal symbols");
            let slot = symbols
                .characters
                .get_mut(key as usize)
                .context("invalid decimal symbol character")?;
            if value >= 0 {
                *slot = value as u16;
            }
            Ok(i32::from(*slot))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DecimalSymbolsText.name(),
        |mut caller: Caller<'_, T>,
         reference: Handle,
         key: i32,
         set: i32,
         value: Option<GuestArray>,
         template: GuestArray| {
            let value = value.map(|value| units(&mut caller, &value)).transpose()?;
            let previous = {
                let mut symbols = state(&caller, &reference)?.lock().expect("decimal symbols");
                if set != 0
                    && key == javawc::wasm::archive_runtime::decimal_format::INTERNATIONAL_CURRENCY
                    && let Some(code) = value.as_deref()
                {
                    let raw = String::from_utf16_lossy(code);
                    let symbol = locale::currency::localized_text(
                        symbols.release,
                        &raw,
                        symbols.locale.each_ref().map(String::as_str),
                        false,
                    )?;
                    symbols.texts[2] = Some(symbol.encode_utf16().collect());
                }
                let slot = symbols
                    .texts
                    .get_mut(key as usize)
                    .context("invalid decimal symbol text")?;
                if set != 0 {
                    *slot = value;
                    return Ok(None);
                }
                slot.clone()
            };
            previous
                .map(|text| char_array(&mut caller, &template, text))
                .transpose()
        },
    )?;
    Ok(())
}

pub(super) fn format_symbols<T>(
    caller: &Caller<'_, T>,
    reference: &Handle,
) -> Result<number::Symbols> {
    let symbols = state(caller, reference)?.lock().expect("decimal symbols");
    Ok(symbols
        .defaults
        .with_public(symbols.characters, &symbols.texts))
}

pub(super) fn number_pattern<T>(
    caller: &Caller<'_, T>,
    reference: &Handle,
    style: i32,
) -> Result<&'static str> {
    let symbols = state(caller, reference)?.lock().expect("decimal symbols");
    symbols
        .defaults
        .number_pattern(style)
        .context("invalid decimal format style")
}

fn state<'a, T>(
    caller: &'a Caller<'_, T>,
    reference: &'a Handle,
) -> Result<&'a Mutex<DecimalSymbols>> {
    reference
        .data(caller)?
        .and_then(|data| data.downcast_ref())
        .context("invalid decimal symbols")
}

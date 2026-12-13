//! Copy the selected locale’s legacy date symbols into the guest object.

use javawc::wasm::archive_runtime::{Import, MODULE, zoned_date_time as abi};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val};

use super::{char_array, locale, symbols};
use crate::runtime_cli::archive::{
    http::GuestArray,
    object::{Payload, PayloadAllocator},
};

type Object = Rooted<StructRef>;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::TimeDisplayName.name(),
        |mut caller: Caller<'_, T>,
         location: Object,
         chars: GuestArray,
         release: i32,
         kind: i32,
         style: i32,
         value: i32| {
            let locale = locale::decimal_locale(&mut caller, &location)?;
            let data = symbols(release, &locale);
            let text = display_name(data, kind, style, value);
            char_array(&mut caller, &chars, text.encode_utf16())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DateSymbolsLoad.name(),
        |mut caller: Caller<'_, T>,
         target: Object,
         location: Object,
         string: Object,
         chars: GuestArray,
         template: GuestArray,
         release: i32| {
            let locale = locale::decimal_locale(&mut caller, &location)?;
            let symbols = symbols(release, &locale);
            let array_type = template.ty(&caller)?;
            let string_type = string.ty(&caller)?;
            let array = ArrayRefPre::new(&mut caller, array_type);
            let string = PayloadAllocator::new(&mut caller, string_type);
            for (index, names) in [
                &symbols.months,
                &symbols.short_months,
                &symbols.weekdays,
                &symbols.short_weekdays,
                &symbols.am_pm,
                &symbols.eras,
            ]
            .into_iter()
            .enumerate()
            {
                let mut values = Vec::with_capacity(names.len());
                for name in names {
                    let characters = char_array(&mut caller, &chars, name.encode_utf16())?;
                    let text = PayloadAllocator::allocate(
                        &mut caller,
                        &string,
                        &[Val::AnyRef(Some(characters.to_anyref()))],
                    )?;
                    values.push(Val::AnyRef(Some(text.to_anyref())));
                }
                let names = ArrayRef::new_fixed(&mut caller, &array, &values)?;
                target.set_payload_field(
                    &mut caller,
                    index,
                    Val::AnyRef(Some(names.to_anyref())),
                )?;
            }
            Ok(())
        },
    )?;
    Ok(())
}

// The first 18 entries are BCE, CE and ISO for each TextStyle. The remaining
// two groups contain narrow months and Monday-first weekdays.
fn display_name(
    data: &'static super::Symbols,
    kind: i32,
    style: i32,
    value: i32,
) -> std::borrow::Cow<'static, str> {
    use std::borrow::Cow;
    let fallback = || Cow::Owned(value.to_string());
    if !(0..6).contains(&style) {
        return fallback();
    }
    let style = style as usize;
    let text = &data.time_text.era_and_calendar;
    let names = data.time_names();
    let standalone = style % 2 == 1;
    let width = [4, 3, 5][style / 2];
    let name = match (kind, value) {
        (abi::TEXT_ERA, 0..=1) => text[3 * style + value as usize],
        (abi::TEXT_ISO, _) => text[3 * style + 2],
        (abi::TEXT_MONTH, 1..=12) => names.months(standalone, width)[value as usize - 1],
        (abi::TEXT_DAY, 1..=7) => names.weekdays(standalone, width)[value as usize % 7 + 1],
        _ => return fallback(),
    };
    Cow::Borrowed(name)
}

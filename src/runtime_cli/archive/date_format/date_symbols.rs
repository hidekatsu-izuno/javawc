//! Copy the selected locale’s legacy date symbols into the guest object.

use javawc::wasm::archive_runtime::{Import, MODULE};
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

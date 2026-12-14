//! Host imports for archive Java class-file models.

use javawc::wasm::archive_runtime::{Import, MODULE, class_file::ReadModel};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, StorageType, ensure, error::Context};

use super::http::{GuestArray, char_array};

type Handle = Rooted<ExternRef>;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    super::symbol::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::ClassFileParse.name(),
        |mut caller: Caller<'_, T>,
         input: GuestArray,
         template: GuestArray|
         -> Result<(Option<Handle>, Option<GuestArray>)> {
            ensure!(
                matches!(input.ty(&caller)?.element_type(), StorageType::I8),
                "classfile input must be a byte array"
            );
            let bytes: Vec<_> = input
                .elems(&mut caller)?
                .map(|byte| byte.unwrap_i32() as u8)
                .collect();
            match ReadModel::parse(&bytes) {
                Ok(model) => Ok((Some(ExternRef::new(&mut caller, model)?), None)),
                Err(message) => Ok((
                    None,
                    Some(char_array(&mut caller, &template, message.encode_utf16())?),
                )),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ClassFileNumber.name(),
        |caller: Caller<'_, T>, handle: Handle, category: i32, property: i32, index: i32| {
            model(&caller, &handle)?
                .number(category, property, index)
                .context("invalid numeric classfile model access")
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ClassFileText.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         category: i32,
         property: i32,
         index: i32,
         template: GuestArray| {
            if category == javawc::wasm::archive_runtime::class_file::NODE {
                let text = model(&caller, &handle)?
                    .annotation_text(index, property)
                    .map(<[u16]>::to_vec);
                return text
                    .map(|units| char_array(&mut caller, &template, units))
                    .transpose();
            }
            if let Some(units) = model(&caller, &handle)?
                .code_text(category, property, index)
                .map(<[u16]>::to_vec)
            {
                return Ok(Some(char_array(&mut caller, &template, units)?));
            }
            let text = model(&caller, &handle)?
                .text(category, property, index)
                .map(str::to_owned);
            text.map(|text| char_array(&mut caller, &template, text.encode_utf16()))
                .transpose()
        },
    )?;
    Ok(())
}

fn model<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a ReadModel> {
    handle
        .data(caller)?
        .and_then(|state| state.downcast_ref())
        .context("invalid classfile model handle")
}

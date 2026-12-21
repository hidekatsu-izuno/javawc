//! Host imports for archive Java class-file models.

use javawc::wasm::archive_runtime::{Import, MODULE, class_file::ReadModel};
use wasmtime::{Caller, ExternRef, Linker, Result, StorageType, ensure, error::Context};

mod frame_locals;
use super::http::{GuestArray, char_array};

use crate::runtime_cli::archive::Handle;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    super::symbol::link(linker)?;
    frame_locals::link(linker)?;
    linker.func_wrap(
        MODULE,
        Import::ClassFileParse.name(),
        |caller: Caller<'_, T>, input: GuestArray, template: GuestArray| {
            parse(caller, input, template, 0)
        },
    )?;
    linker.func_wrap(MODULE, Import::ClassFileParseOptions.name(), parse::<T>)?;
    linker.func_wrap(
        MODULE,
        Import::ClassFileFindEntry.name(),
        |mut caller: Caller<'_, T>, handle: Handle, table: i32, key: GuestArray| -> Result<i32> {
            let units = super::http::units(&mut caller, &key)?;
            Ok(model(&caller, &handle)?.find_builder_entry(table, &units).unwrap_or(-1))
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
            // A byte[] template transfers the stored bytes without UTF-16 conversion.
            use javawc::wasm::archive_runtime::class_file::{ATTRIBUTE_BYTES, HASH_BYTES};
            if matches!(category, ATTRIBUTE_BYTES | HASH_BYTES) {
                let source = model(&caller, &handle)?;
                let bytes = if category == ATTRIBUTE_BYTES {
                    source.attribute_bytes(property, index)
                } else {
                    source.module_hash(index)
                }.context("invalid class file byte payload")?.to_vec();
                return crate::runtime_cli::http_io::bytes_array(&mut caller, &template, &bytes).map(Some);
            }
            if category == javawc::wasm::archive_runtime::class_file::PARAMETER_NAME {
                return model(&caller, &handle)?
                    .parameter_name(property, index)
                    .map(|units| char_array(&mut caller, &template, units))
                    .transpose();
            }
            if category == javawc::wasm::archive_runtime::class_file::BUILDER_KEY {
                return model(&caller, &handle)?.builder_key(property, index)
                    .map(|units| char_array(&mut caller, &template, units))
                    .transpose();
            }
            if category == javawc::wasm::archive_runtime::class_file::DEBUG_STRING {
                let text = model(&caller, &handle)?.debug_string(property, index);
                return text.map(|s| char_array(&mut caller, &template, s.encode_utf16())).transpose();
            }
            if category == javawc::wasm::archive_runtime::class_file::POOL_RECORD {
                return model(&caller, &handle)?.pool_utf8(index)
                    .map(|units| char_array(&mut caller, &template, units))
                    .transpose();
            }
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

fn parse<T: 'static>(
    mut caller: Caller<'_, T>,
    input: GuestArray,
    template: GuestArray,
    options: i32,
) -> Result<(Option<Handle>, Option<GuestArray>)> {
    ensure!(
        matches!(input.ty(&caller)?.element_type(), StorageType::I8),
        "classfile input must be a byte array"
    );
    let bytes: Vec<_> = input
        .elems(&mut caller)?
        .map(|byte| byte.unwrap_i32() as u8)
        .collect();
    match ReadModel::parse_with_options(&bytes, options) {
        Ok(model) => Ok((Some(ExternRef::new(&mut caller, model)?), None)),
        Err(message) => Ok((
            None,
            Some(char_array(&mut caller, &template, message.encode_utf16())?),
        )),
    }
}

fn model<'a, T>(caller: &'a Caller<'_, T>, handle: &Handle) -> Result<&'a ReadModel> {
    crate::runtime_cli::archive::host_ref(caller, &handle, "invalid classfile model handle")
}

//! Transfer bounded JAR manifest input and parsed records between Java and Rust.

use std::sync::Mutex;

use javawc::wasm::archive_runtime::{Import, MODULE, jar_manifest as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, error::Context};

use super::http::{GuestArray, char_array, units};
use crate::runtime_cli::http_io::{GuestBytes, bytes_array};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::JarManifestRead.name(),
        |mut caller: Caller<'_, T>, profile: i32| {
            ExternRef::new(
                &mut caller,
                Mutex::new(abi::Parser::new(u16::try_from(profile)?)),
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JarManifestPush.name(),
        |mut caller: Caller<'_, T>, handle: Rooted<ExternRef>, array: GuestArray, count: i32| {
            let input = GuestBytes::new(&caller, &array, 0, count.max(0))?;
            let mut bytes = vec![0; input.len()];
            input.copy_to(&mut caller, 0, &mut bytes)?;
            parser(&caller, &handle)?
                .lock()
                .unwrap()
                .push(&bytes, count <= 0);
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JarManifestNext.name(),
        |mut caller: Caller<'_, T>, handle: Rooted<ExternRef>, template: GuestArray| {
            let record = parser(&caller, &handle)?.lock().unwrap().record();
            Ok(match record {
                abi::Record::Attribute(name, value) => (
                    abi::ATTRIBUTE,
                    Some(char_array(&mut caller, &template, name.encode_utf16())?),
                    Some(char_array(&mut caller, &template, value.encode_utf16())?),
                ),
                abi::Record::Section(name) => (
                    abi::SECTION,
                    Some(char_array(&mut caller, &template, name.encode_utf16())?),
                    None,
                ),
                abi::Record::Invalid(message) => (
                    abi::INVALID,
                    Some(char_array(&mut caller, &template, message.encode_utf16())?),
                    None,
                ),
                abi::Record::NeedInput => (abi::NEED_INPUT, None, None),
                abi::Record::End => (abi::END, None, None),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JarManifestFold.name(),
        |mut caller: Caller<'_, T>,
         name: GuestArray,
         value: GuestArray,
         template: GuestArray,
         flags: i32| {
            let name = units(&mut caller, &name)?;
            let value = units(&mut caller, &value)?;
            bytes_array(
                &mut caller,
                &template,
                &abi::fold(
                    &name,
                    &value,
                    flags & abi::VERSION_LINE != 0,
                    flags & abi::LEGACY_FOLD != 0,
                ),
            )
        },
    )?;
    Ok(())
}

fn parser<'a, T>(
    caller: &'a Caller<'_, T>,
    handle: &Rooted<ExternRef>,
) -> Result<&'a Mutex<abi::Parser>> {
    handle
        .data(caller)?
        .and_then(|value| value.downcast_ref::<Mutex<abi::Parser>>())
        .context("invalid JAR manifest parser handle")
}

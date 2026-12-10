//! Host operations for a Java charset encoder's current buffer window.

use javawc::wasm::archive_runtime::{
    Import, MODULE, charset_decoder as decoder, charset_encoder as encoder,
};
use wasmtime::{ArrayRef, Caller, Linker, Result, Rooted, StorageType, ensure};

use super::charset;
use crate::runtime_cli::http_io::{GuestBytes, bytes_array};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CharsetEncoderStep.name(),
        |mut caller: Caller<'_, T>,
         source: Rooted<ArrayRef>,
         start: i32,
         length: i32,
         capacity: i32,
         kind: i32,
         flags: i32,
         replacement: Rooted<ArrayRef>,
         malformed: i32,
         unmappable: i32| {
            ensure!(valid(kind), "invalid charset encoder kind");
            let input = read_units(&mut caller, &source, start, length)?;
            let replacement_len = i32::try_from(replacement.len(&caller)?)?;
            let mut bytes = vec![0; replacement_len as usize];
            GuestBytes::new(&caller, &replacement, 0, replacement_len)?.copy_to(
                &mut caller,
                0,
                &mut bytes,
            )?;
            let step = encoder::encode(
                &input,
                usize::try_from(capacity)?,
                encoder::Options {
                    kind,
                    flags,
                    malformed,
                    unmappable,
                    replacement: &bytes,
                },
            );
            let result = bytes_array(&mut caller, &replacement, &step.bytes)?;
            Ok((
                result,
                step.consumed as i32,
                step.status,
                step.error_len as i32,
                i32::from(step.bom_written),
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CharsetEncoderLegalReplacement.name(),
        |mut caller: Caller<'_, T>, kind: i32, bytes: Rooted<ArrayRef>| {
            ensure!(valid(kind), "invalid charset encoder kind");
            let length = i32::try_from(bytes.len(&caller)?)?;
            let mut replacement = vec![0; length as usize];
            GuestBytes::new(&caller, &bytes, 0, length)?.copy_to(
                &mut caller,
                0,
                &mut replacement,
            )?;
            let legal = charset::decode_complete(
                kind,
                &replacement,
                &[],
                decoder::REPORT,
                decoder::REPORT,
                &mut Vec::new(),
            )
            .is_ok();
            Ok(i32::from(legal))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CharsetEncoderCanEncode.name(),
        |mut caller: Caller<'_, T>,
         kind: i32,
         source: Rooted<ArrayRef>,
         start: i32,
         length: i32| {
            ensure!(valid(kind), "invalid charset encoder kind");
            let input = read_units(&mut caller, &source, start, length)?;
            Ok(i32::from(encoder::can_encode(kind, &input)))
        },
    )?;
    Ok(())
}

fn read_units<T>(
    caller: &mut Caller<'_, T>,
    source: &Rooted<ArrayRef>,
    start: i32,
    length: i32,
) -> Result<Vec<u16>> {
    ensure!(
        matches!(source.ty(&*caller)?.element_type(), StorageType::I16),
        "expected a guest char array"
    );
    let start = u32::try_from(start)?;
    let length = u32::try_from(length)?;
    let capacity = source.len(&*caller)?;
    ensure!(
        start <= capacity && length <= capacity - start,
        "guest char array range is out of bounds"
    );
    (start..start + length)
        .map(|index| {
            source
                .get(&mut *caller, index)
                .map(|value| value.unwrap_i32() as u16)
        })
        .collect()
}

fn valid(kind: i32) -> bool {
    (decoder::UTF8..=decoder::WINDOWS_1252).contains(&kind)
}

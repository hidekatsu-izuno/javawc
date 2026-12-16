//! Host operations for a Java charset encoder's current buffer window.

use javawc::wasm::archive_runtime::{
    Import, MODULE, charset_decoder as decoder, charset_encoder as encoder,
};
use wasmtime::{ArrayRef, Caller, Linker, Result, Rooted, ensure};

use super::charset;
use crate::runtime_cli::http_io::bytes_array;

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
            let input = super::super::structured::char_range(&mut caller, &source, start, length)?;
            let replacement_len = replacement.len(&caller)? as usize;
            let capacity = usize::try_from(capacity)?;
            let step = replacement.with_i8_range(&mut caller, 0, replacement_len, |bytes| {
                encoder::encode(
                    &input,
                    capacity,
                    encoder::Options {
                        kind,
                        flags,
                        malformed,
                        unmappable,
                        replacement: bytes,
                    },
                )
            })?;
            let result = bytes_array(&mut caller, &replacement, &step.bytes)?;
            Ok((
                result,
                step.consumed as i32,
                step.status,
                step.error_len as i32,
                step.pending_base
                    .map(i32::from)
                    .unwrap_or_else(|| i32::from(step.bom_written) | i32::from(step.iso2022.0)),
            ))
        },
    )?;
    for (name, legacy) in Import::CharsetEncoderLegalReplacement.utf16_bindings() {
        linker.func_wrap(
            MODULE,
            name,
            move |mut caller: Caller<'_, T>, kind: i32, bytes: Rooted<ArrayRef>| {
                ensure!(valid(kind), "invalid charset encoder kind");
                let length = bytes.len(&caller)? as usize;
                let legal = bytes.with_i8_range(&mut caller, 0, length, |replacement| {
                    (matches!(kind, 219 | 221) && replacement == [0xfe, 0xfe])
                        || charset::decode_complete(
                            legacy,
                            kind,
                            replacement,
                            &[],
                            decoder::REPORT,
                            decoder::REPORT,
                            &mut Vec::new(),
                        )
                        .is_ok()
                })?;
                Ok(i32::from(legal))
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::CharsetEncoderCanEncode.name(),
        |mut caller: Caller<'_, T>,
         kind: i32,
         source: Rooted<ArrayRef>,
         start: i32,
         length: i32| {
            ensure!(valid(kind), "invalid charset encoder kind");
            let input = super::super::structured::char_range(&mut caller, &source, start, length)?;
            Ok(i32::from(encoder::can_encode(kind, &input)))
        },
    )?;
    Ok(())
}

fn valid(kind: i32) -> bool {
    decoder::valid_kind(kind)
}

//! Base64 conversion of guest byte arrays.

mod codec;
mod streams;

use javawc::wasm::archive_runtime::{Import, MODULE, base64 as abi};
use wasmtime::{AsContextMut, Caller, Linker, Result};

use super::http::{GuestArray, char_array};
use crate::runtime_cli::http_io::{GuestBytes, bytes_array};

type DecodeResult = (i32, Option<GuestArray>, Option<GuestArray>);

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(MODULE, Import::Base64Encode.name(), encode::<T>)?;
    linker.func_wrap(MODULE, Import::Base64Decode.name(), decode::<T>)?;
    linker.func_wrap(MODULE, Import::Base64Separator.name(), separator::<T>)?;
    streams::link(linker)?;
    Ok(())
}

fn read(mut store: impl AsContextMut, array: &GuestArray) -> Result<Vec<u8>> {
    let length = i32::try_from(array.len(&store)?)?;
    let input = GuestBytes::new(&store, array, 0, length)?;
    let mut bytes = vec![0; input.len()];
    input.copy_to(&mut store, 0, &mut bytes)?;
    Ok(bytes)
}

fn encode<T: 'static>(
    mut caller: Caller<'_, T>,
    dialect: i32,
    padding: i32,
    line_length: i32,
    newline: Option<GuestArray>,
    input: GuestArray,
    output: Option<GuestArray>,
) -> Result<(i32, Option<GuestArray>)> {
    let line_length = usize::try_from(line_length)?;
    wasmtime::ensure!(line_length % 4 == 0, "invalid Base64 line length");
    let padding = padding != 0;
    let newline = newline
        .as_ref()
        .map(|array| read(&mut caller, array))
        .transpose()?
        .unwrap_or_default();
    let Some(length) = codec::encoded_length(
        input.len(&caller)? as usize,
        padding,
        line_length,
        newline.len(),
    )
    .and_then(|length| i32::try_from(length).ok()) else {
        return Ok((
            if output.is_some() {
                abi::TOO_SMALL
            } else {
                abi::OUT_OF_MEMORY
            },
            None,
        ));
    };
    if let Some(output) = &output
        && output.len(&caller)? < length as u32
    {
        return Ok((abi::TOO_SMALL, None));
    }
    let bytes = read(&mut caller, &input)?;
    let mut encoded = Vec::new();
    if encoded.try_reserve_exact(length as usize).is_err() {
        return Ok((abi::OUT_OF_MEMORY, None));
    }
    codec::encode(
        &bytes,
        dialect == abi::URL,
        padding,
        line_length,
        &newline,
        &mut encoded,
    );
    let array = write(&mut caller, &input, output.as_ref(), &encoded)?;
    Ok((length, array))
}

fn decode<T: 'static>(
    mut caller: Caller<'_, T>,
    dialect: i32,
    base: i32,
    input: GuestArray,
    output: Option<GuestArray>,
    chars: GuestArray,
) -> Result<DecodeResult> {
    let base = usize::try_from(base)?;
    let mime = dialect == abi::MIME;
    let bytes = read(&mut caller, &input)?;
    let length = match codec::decoded_length(&bytes, mime) {
        Ok(length) => length,
        Err(error) => return invalid(&mut caller, &chars, error),
    };
    if let Some(output) = &output
        && (output.len(&caller)? as usize) < length
    {
        return Ok((abi::TOO_SMALL, None, None));
    }
    let mut decoded = Vec::new();
    if decoded.try_reserve_exact(length).is_err() {
        return Ok((abi::OUT_OF_MEMORY, None, None));
    }
    if let Err(error) = codec::decode(&bytes, dialect == abi::URL, mime, base, &mut decoded) {
        if let Some(output) = output.as_ref() {
            write(&mut caller, &input, Some(output), &decoded)?;
        }
        return invalid(&mut caller, &chars, error);
    }
    let array = write(&mut caller, &input, output.as_ref(), &decoded)?;
    Ok((i32::try_from(decoded.len())?, array, None))
}

fn write(
    mut store: impl AsContextMut,
    template: &GuestArray,
    output: Option<&GuestArray>,
    bytes: &[u8],
) -> Result<Option<GuestArray>> {
    if let Some(output) = output {
        let target = GuestBytes::new(&store, output, 0, i32::try_from(bytes.len())?)?;
        target.copy_from(&mut store, 0, bytes)?;
        Ok(None)
    } else {
        bytes_array(store, template, bytes).map(Some)
    }
}

fn invalid(
    caller: &mut impl AsContextMut,
    chars: &GuestArray,
    error: codec::DecodeError,
) -> Result<DecodeResult> {
    let message = char_array(caller, chars, error.to_string().encode_utf16())?;
    Ok((abi::INVALID, None, Some(message)))
}

fn separator<T: 'static>(
    mut caller: Caller<'_, T>,
    separator: GuestArray,
    chars: GuestArray,
) -> Result<Option<GuestArray>> {
    let bytes = read(&mut caller, &separator)?;
    codec::invalid_separator(&bytes)
        .map(|byte| {
            let message = format!("Illegal base64 line separator character 0x{byte:x}");
            char_array(&mut caller, &chars, message.encode_utf16())
        })
        .transpose()
}

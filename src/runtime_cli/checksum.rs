//! Incremental zlib-compatible checksums for Java native bindings.

use wasmtime::{Caller, Result, bail, component::WasmList, error::Context};

use super::{http_host::HostState, native_memory::Memory};

pub(super) const CORE_MODULE: &str = "javawc:runtime/zip-checksum";
pub(super) const COMPONENT_INTERFACE: &str = "javawc:runtime/zip-checksum@0.1.0";
const BUFFER: &str = "javawc-checksum-buffer";

fn update(algorithm: i32) -> Result<fn(u32, &[u8]) -> u32> {
    Ok(match algorithm {
        0 => zlib_rs::adler32::adler32,
        1 => zlib_rs::crc32::crc32,
        _ => bail!("unknown Java ZIP checksum algorithm"),
    })
}

fn byte(algorithm: i32, checksum: i32, byte: i32) -> Result<i32> {
    Ok(update(algorithm)?(checksum as u32, &[byte as u8]) as i32)
}

fn direct(
    memory: &Memory,
    algorithm: i32,
    checksum: i32,
    address: i64,
    offset: i32,
    length: i32,
) -> Result<i32> {
    let update = update(algorithm)?;
    if address == 0 || length == 0 {
        return Ok(checksum);
    }
    let offset = i64::from(u32::try_from(offset)?);
    let address = address
        .checked_add(offset)
        .context("native checksum address overflow")?;
    let mut value = checksum as u32;
    memory.with_chunks(address, i64::from(length), |chunk| {
        value = update(value, chunk)
    })?;
    Ok(value as i32)
}

pub(super) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    memory: fn(&T) -> &Memory,
) -> Result<()> {
    linker.func_wrap(CORE_MODULE, "update-byte", byte)?;
    linker.func_wrap(
        CORE_MODULE,
        "update-bytes",
        |mut caller: Caller<'_, T>, algorithm: i32, checksum: i32, offset: i32, length: i32| {
            let update = update(algorithm)?;
            let buffer = caller
                .get_export(BUFFER)
                .and_then(|export| export.into_memory())
                .context("missing Java ZIP checksum buffer")?;
            let offset = usize::try_from(offset)?;
            let length = usize::try_from(length)?;
            let bytes = buffer
                .data(&caller)
                .get(offset..)
                .and_then(|tail| tail.get(..length))
                .context("Java ZIP checksum buffer range out of bounds")?;
            Ok(update(checksum as u32, bytes) as i32)
        },
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "update-direct",
        move |caller: Caller<'_, T>,
              algorithm: i32,
              checksum: i32,
              address: i64,
              offset: i32,
              length: i32| {
            direct(
                memory(caller.data()),
                algorithm,
                checksum,
                address,
                offset,
                length,
            )
        },
    )?;
    Ok(())
}

pub(super) fn link(linker: &mut wasmtime::component::Linker<HostState>) -> Result<()> {
    let mut interface = linker.instance(COMPONENT_INTERFACE)?;
    interface.func_wrap("update-byte", |_, (algorithm, checksum, value)| {
        Ok((byte(algorithm, checksum, value)?,))
    })?;
    interface.func_wrap(
        "update-direct",
        |store, (algorithm, checksum, address, offset, length)| {
            Ok((direct(
                &store.data().native_memory,
                algorithm,
                checksum,
                address,
                offset,
                length,
            )?,))
        },
    )?;
    interface.func_wrap(
        "update-bytes",
        |store, (algorithm, checksum, bytes): (i32, i32, WasmList<u8>)| {
            Ok((update(algorithm)?(checksum as u32, bytes.as_le_slice(&store)) as i32,))
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {}

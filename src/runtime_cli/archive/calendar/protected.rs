//! Synchronize protected Calendar storage without keeping WasmGC roots
//! inside native state. Java code can retain both arrays across calls.
use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::MutexExt;
use super::super::object::Payload;
use super::*;
use wasmtime::Val;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(MODULE, Import::CalendarSync.name(), sync::<T>)?;
    Ok(())
}

fn sync<T>(
    mut caller: Caller<'_, T>,
    object: Rooted<StructRef>,
    handle: Handle,
    input: i32,
) -> Result<()> {
    let mut slot = |index: u32| object.payload_field(&mut caller, index as usize);
    let values = slot(abi::FIELDS)?;
    let values = values
        .anyref()
        .flatten()
        .context("missing Calendar.fields")?;
    let flags = slot(abi::IS_SET_ARRAY)?;
    let flags = flags
        .anyref()
        .flatten()
        .context("missing Calendar.isSet")?;
    let millis = slot(abi::MILLIS)?.unwrap_i64();
    let valid = slot(abi::TIME_SET)?.unwrap_i32() != 0;
    let partial = slot(abi::FIELDS_SET)?.unwrap_i32() != 0;
    let all = slot(abi::ALL_FIELDS)?.unwrap_i32() != 0;
    let values = values.rooted_array(&mut caller)?.context("expected int[]")?;
    let flags = flags.rooted_array(&mut caller)?.context("expected boolean[]")?;
    let n = FIELD_COUNT.min(values.len(&caller)? as usize);
    if input != 0 {
        let mut fields = [0; FIELD_COUNT];
        for (i, value) in fields.iter_mut().enumerate().take(n) {
            *value = i64::from(values.get(&mut caller, i as u32)?.unwrap_i32());
        }
        let mut c = state(&caller, &handle)?.lock_unpoisoned();
        c.time = valid.then_some(millis);
        c.last_time = millis;
        c.complete = partial && all;
        c.all_fields = all;
        c.partial = partial;
        c.fields[..n].copy_from_slice(&fields[..n]);
    } else {
        let (fields, stamps, time, partial, complete, all) = {
            let c = state(&caller, &handle)?.lock_unpoisoned();
            (c.fields, c.stamps, c.time, c.partial, c.complete, c.all_fields)
        };
        for (i, &value) in fields.iter().enumerate().take(n) {
            values.set(&mut caller, i as u32, Val::I32(value as i32))?;
        }
        for (i, &stamp) in stamps.iter().enumerate().take(flags.len(&caller)? as usize) {
            flags.set(&mut caller, i as u32, Val::I32(i32::from(stamp != 0)))?;
        }
        if let Some(time) = time {
            object.set_payload_field(&mut caller, abi::MILLIS as usize, Val::I64(time))?;
        }
        for (index, value) in [
            (abi::TIME_SET, time.is_some()),
            (abi::FIELDS_SET, partial || complete),
            (abi::ALL_FIELDS, complete || all),
        ] {
            object.set_payload_field(&mut caller, index as usize, Val::I32(i32::from(value)))?;
        }
    }
    Ok(())
}

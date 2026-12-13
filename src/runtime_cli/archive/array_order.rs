//! Java primitive ordering over a range of a guest WasmGC array.

use std::{cmp::Ordering, ops::Range};

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{ArrayRef, Caller, Linker, Result, Rooted, StorageType, Val, ValType, bail, ensure};

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::SortLongArray.name(),
        |mut caller: Caller<'_, T>, array: Rooted<ArrayRef>| {
            let length = array.len(&caller)?;
            sort_range(&mut caller, array, 0..length, i32::from(b'J'))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::SortPrimitiveArray.name(),
        |mut caller: Caller<'_, T>, array: Rooted<ArrayRef>, start: i32, end: i32, kind: i32| {
            let start = u32::try_from(start)?;
            let end = u32::try_from(end)?;
            ensure!(
                start <= end && end <= array.len(&caller)?,
                "invalid primitive sort range"
            );
            sort_range(&mut caller, array, start..end, kind)
        },
    )?;
    Ok(())
}

fn sort_range<T>(
    caller: &mut Caller<'_, T>,
    array: Rooted<ArrayRef>,
    range: Range<u32>,
    descriptor: i32,
) -> Result<()> {
    use StorageType::{I8, I16, ValType as Storage};

    let storage = array.ty(&*caller)?.element_type().clone();
    let kind = u8::try_from(descriptor)?;
    match (kind, storage) {
        (b'B', I8) => sort_bytes(caller, &array, range),
        (b'S' | b'C', I16) => {
            if range.len() < 2 {
                return Ok(());
            }
            let mut items = vec![0; range.len()];
            array.copy_i16_range_to_slice(&mut *caller, range.start, &mut items)?;
            if kind == b'S' {
                items.sort_unstable_by_key(|&n| n as i16);
            } else {
                items.sort_unstable();
            }
            array.copy_i16_range_from_slice(caller, range.start, &items)
        }
        (b'I', Storage(ValType::I32)) => write_sorted(
            caller,
            &array,
            range,
            Val::unwrap_i32,
            Val::I32,
            <[i32]>::sort_unstable,
        ),
        (b'J', Storage(ValType::I64)) => write_sorted(
            caller,
            &array,
            range,
            Val::unwrap_i64,
            Val::I64,
            <[i64]>::sort_unstable,
        ),
        (b'F', Storage(ValType::F32)) => write_sorted(
            caller,
            &array,
            range,
            Val::unwrap_f32,
            |value| Val::F32(value.to_bits()),
            |items| {
                items
                    .sort_unstable_by(|a, b| float_order(a.is_nan(), b.is_nan(), || a.total_cmp(b)))
            },
        ),
        (b'D', Storage(ValType::F64)) => write_sorted(
            caller,
            &array,
            range,
            Val::unwrap_f64,
            |value| Val::F64(value.to_bits()),
            sort_doubles,
        ),
        _ => bail!("invalid primitive sort array type"),
    }
}

fn sort_bytes<T>(
    caller: &mut Caller<'_, T>,
    array: &Rooted<ArrayRef>,
    range: Range<u32>,
) -> Result<()> {
    const SMALL: usize = 128;
    if range.len() < 2 {
        return Ok(());
    }
    if range.len() <= SMALL {
        let mut buffer = [0; SMALL];
        let bytes = &mut buffer[..range.len()];
        array.copy_i8_range_to_slice(&mut *caller, range.start, bytes)?;
        bytes.sort_unstable_by_key(|&n| n as i8);
        return array.copy_i8_range_from_slice(caller, range.start, bytes);
    }

    // A Java array has at most i32::MAX elements, so every count fits u32.
    // Finish reading before reusing the same buffer for the output runs.
    let mut buffer = [0; 4096];
    let mut counts = [0u32; 256];
    let mut offset = range.start;
    while offset < range.end {
        let len = buffer.len().min((range.end - offset) as usize);
        array.copy_i8_range_to_slice(&mut *caller, offset, &mut buffer[..len])?;
        for &byte in &buffer[..len] {
            counts[byte as usize] += 1;
        }
        offset += len as u32;
    }
    offset = range.start;
    let mut used = 0;
    for value in i8::MIN..=i8::MAX {
        let mut remaining = counts[value as u8 as usize] as usize;
        while remaining != 0 {
            let n = remaining.min(buffer.len() - used);
            buffer[used..used + n].fill(value as u8);
            used += n;
            remaining -= n;
            if used == buffer.len() {
                array.copy_i8_range_from_slice(&mut *caller, offset, &buffer)?;
                offset += used as u32;
                used = 0;
            }
        }
    }
    if used != 0 {
        array.copy_i8_range_from_slice(caller, offset, &buffer[..used])?;
    }
    Ok(())
}

fn write_sorted<T, E>(
    caller: &mut Caller<'_, T>,
    array: &Rooted<ArrayRef>,
    range: Range<u32>,
    read: fn(&Val) -> E,
    write: fn(E) -> Val,
    sort: impl FnOnce(&mut [E]),
) -> Result<()> {
    if range.len() < 2 {
        return Ok(());
    }
    let mut items = Vec::with_capacity(range.len());
    for index in range.clone() {
        items.push(read(&array.get(&mut *caller, index)?));
    }
    sort(&mut items);
    for (index, value) in range.zip(items) {
        array.set(&mut *caller, index, write(value))?;
    }
    Ok(())
}

fn sort_doubles(items: &mut [f64]) {
    // Keep raw NaN payloads in encounter order while moving them after numbers.
    let mut end = items
        .iter()
        .rposition(|value| !value.is_nan())
        .map_or(0, |index| index + 1);
    for index in (0..end).rev() {
        if items[index].is_nan() {
            end -= 1;
            items.swap(index, end);
        }
    }
    items[..end].sort_unstable_by(f64::total_cmp);
}

fn float_order(a_nan: bool, b_nan: bool, finite_order: impl FnOnce() -> Ordering) -> Ordering {
    if a_nan || b_nan {
        a_nan.cmp(&b_nan)
    } else {
        finite_order()
    }
}

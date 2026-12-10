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
        (b'B', I8) => write_sorted(caller, &array, range, Val::unwrap_i32, Val::I32, |items| {
            items.sort_unstable_by_key(|&value| value as i8);
        }),
        (b'S', I16) => write_sorted(caller, &array, range, Val::unwrap_i32, Val::I32, |items| {
            items.sort_unstable_by_key(|&value| value as i16);
        }),
        (b'C', I16) => write_sorted(caller, &array, range, Val::unwrap_i32, Val::I32, |items| {
            items.sort_unstable_by_key(|&value| value as u16);
        }),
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

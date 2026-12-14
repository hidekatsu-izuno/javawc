//! Java object-stream primitive arrays. The guest owns framing and handles.
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{ArrayRef, Caller, Linker, Result, Rooted, StorageType, ValType, bail, ensure};

const BLOCK: usize = 1024;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    for (import, encode) in [
        (Import::EncodeObjectArrayBlock, true),
        (Import::DecodeObjectArrayBlock, false),
    ] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  array: Rooted<ArrayRef>,
                  start: i32,
                  count: i32,
                  bytes: Rooted<ArrayRef>| {
                convert(
                    &mut caller,
                    &array,
                    u32::try_from(start)?,
                    usize::try_from(count)?,
                    &bytes,
                    encode,
                )
            },
        )?;
    }
    Ok(())
}

fn convert<T>(
    caller: &mut Caller<'_, T>,
    array: &ArrayRef,
    start: u32,
    count: usize,
    bytes: &ArrayRef,
    encode: bool,
) -> Result<()> {
    use StorageType::{I8, I16, ValType as Storage};
    // Fixed-size typed slices keep the allocation bounded even for malformed
    // imports. No GC array is borrowed while a second one is being accessed.
    macro_rules! transfer {
        ($ty:ty, $read:ident, $write:ident, $canonical:expr) => {{
            const WIDTH: usize = size_of::<$ty>();
            ensure!(count <= BLOCK / WIDTH, "oversized serialized array block");
            let mut items = [<$ty>::default(); BLOCK / WIDTH];
            let items = &mut items[..count];
            if encode {
                array.$read(&mut *caller, start, items)?;
                let mut buf = [0u8; BLOCK];
                let wire = &mut buf[..count * WIDTH];
                for (word, &value) in wire.as_chunks_mut::<WIDTH>().0.iter_mut().zip(items.iter()) {
                    *word = ($canonical)(value).to_be_bytes();
                }
                bytes.copy_i8_range_from_slice(caller, 0, wire)
            } else {
                bytes.with_i8_range(&mut *caller, 0, count * WIDTH, |wire| {
                    for (value, &word) in items.iter_mut().zip(wire.as_chunks::<WIDTH>().0) {
                        *value = <$ty>::from_be_bytes(word);
                    }
                })?;
                array.$write(caller, start, items)
            }
        }};
    }
    match array.ty(&*caller)?.element_type() {
        // byte[] uses the existing direct copy. Only boolean[] comes here.
        I8 => {
            ensure!(count <= BLOCK, "oversized serialized boolean block");
            let mut buf = [0; BLOCK];
            let values = &mut buf[..count];
            if encode {
                array.copy_i8_range_to_slice(&mut *caller, start, values)?;
            } else {
                bytes.copy_i8_range_to_slice(&mut *caller, 0, values)?;
            }
            for value in values.iter_mut() {
                *value = u8::from(*value != 0);
            }
            if encode {
                bytes.copy_i8_range_from_slice(caller, 0, values)
            } else {
                array.copy_i8_range_from_slice(caller, start, values)
            }
        }
        I16 => transfer!(
            u16,
            copy_i16_range_to_slice,
            copy_i16_range_from_slice,
            std::convert::identity::<u16>
        ),
        Storage(ValType::I32) => transfer!(
            i32,
            copy_i32_range_to_slice,
            copy_i32_range_from_slice,
            std::convert::identity::<i32>
        ),
        Storage(ValType::I64) => transfer!(
            i64,
            copy_i64_range_to_slice,
            copy_i64_range_from_slice,
            std::convert::identity::<i64>
        ),
        Storage(ValType::F32) => transfer!(
            f32,
            copy_f32_range_to_slice,
            copy_f32_range_from_slice,
            |v: f32| if v.is_nan() {
                f32::from_bits(0x7fc00000)
            } else {
                v
            }
        ),
        Storage(ValType::F64) => transfer!(
            f64,
            copy_f64_range_to_slice,
            copy_f64_range_from_slice,
            |v: f64| if v.is_nan() {
                f64::from_bits(0x7ff8000000000000)
            } else {
                v
            }
        ),
        _ => bail!("expected a primitive array"),
    }
}

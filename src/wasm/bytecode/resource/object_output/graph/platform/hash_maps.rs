//! Serialize HashMap, LinkedHashMap and ConcurrentHashMap entries.

use super::*;
use crate::wasm::bytecode::collections::map::wire as table;

pub(super) fn write<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let concurrent =
        linker.classes.builtin(class) == Some(Builtin::Collections(Collection::ConcurrentHashMap));
    if concurrent {
        legacy_segments(stream, linker, code)?;
    } else {
        for (kind, index) in [
            (b'F', table::WIRE_LOAD_FACTOR),
            (b'I', table::WIRE_THRESHOLD),
        ] {
            let mut value = Vec::new();
            field(class, index, 1, &mut value);
            primitive(stream, kind, value, linker, code)?;
        }
        // The two custom integers are written together in one primitive block.
        tag(stream, 0x77, linker, code)?;
        tag(stream, 8, linker, code)?;
        let mut capacity = Vec::new();
        table::capacity(class, 1, linker, &mut capacity)?;
        primitive(stream, b'I', capacity, linker, code)?;
        let mut size = Vec::new();
        field(class, table::WIRE_SIZE, 1, &mut size);
        primitive(stream, b'I', size, linker, code)?;
    }

    let locals = table::write_entries(
        class,
        1,
        |key, value, linker, code| {
            write_member(key, linker, code);
            write_member(value, linker, code);
        },
        linker,
        code,
    )?;
    if concurrent {
        // No size prefix. ObjectOutputStream writes the final null key and value.
        for _ in 0..2 {
            write_member([crate::wasm::bytecode::NIL], linker, code);
        }
    }
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(locals)
}

// Materialize the JDK's compatibility fields only during serialization.
// Use ordinary object handles so replaceObject sees the array, each segment,
// and each nonfair sync. None of these locks participates in map operations.
fn legacy_segments<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::concurrent::Class::MapSegment;
    const SEGMENT_COUNT: i32 = 16;
    let array = linker.classes.load(platform::SEGMENTS)?;
    let kind = Builtin::Concurrent(MapSegment);
    let segment = linker.builtin_instance(kind);
    let load_factor = platform::slot(kind, "loadFactor").expect("segment load factor");
    for value in [
        SEGMENT_COUNT - 1,
        32 - SEGMENT_COUNT.trailing_zeros() as i32,
    ] {
        primitive(stream, b'I', [W::I32Const(value)], linker, code)?;
    }
    // Reuse the entry writer's bucket index, array and node locals.
    let (index, segments, entry) = (2, 3, 4);
    code.extend([
        W::I32Const(SEGMENT_COUNT),
        W::ArrayNewDefault(array),
        W::LocalSet(segments),
        W::Loop(BlockType::Empty),
        W::StructNewDefault(segment),
        W::LocalTee(entry),
        cast(segment),
        W::F32Const(table::WIRE_DEFAULT_LOAD.into()),
        W::StructSet {
            struct_type_index: segment,
            field_index: load_factor,
        },
        W::LocalGet(segments),
        cast(array),
        W::LocalGet(index),
        W::LocalGet(entry),
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::I32Const(SEGMENT_COUNT),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::I32Const(0),
        W::LocalSet(index),
    ]);
    write_member([W::LocalGet(segments)], linker, code);
    Ok(())
}

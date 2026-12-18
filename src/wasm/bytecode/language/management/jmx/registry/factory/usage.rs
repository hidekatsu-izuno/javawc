//! MemoryMXBean and MemoryPoolMXBean share the MemoryUsage mapping.
use super::*;
use crate::wasm::bytecode::language::management::open_data::{Mapping, Shape};
const SAMPLE: u32 = 2;

pub(super) fn get<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::Block(BlockType::Empty));
    for name in ["HeapMemoryUsage", "NonHeapMemoryUsage"] {
        equals(1, name, l, c)?;
        memory(class, l, c)?;
        c.extend([
            W::Call(virtual_call(
                MEMORY,
                &format!("get{name}"),
                "()Ljava/lang/management/MemoryUsage;",
                l,
            )?),
            W::LocalSet(SAMPLE),
            W::Br(1),
            W::End,
        ]);
    }
    c.push(W::End);
    c.extend([
        W::LocalGet(SAMPLE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.push(W::LocalGet(SAMPLE));
    convert(l, c);
    c.extend([W::Return, W::End]);
    Ok(())
}

pub(super) fn convert<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::Call(l.management_data(Mapping::Value(Shape::Usage))));
}

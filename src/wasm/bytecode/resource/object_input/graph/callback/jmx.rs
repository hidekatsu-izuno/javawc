//! Decode the descriptor appended by the two JMX metadata base classes.
use super::*;
use crate::wasm::bytecode::{
    collections,
    language::management::jmx::{IMMUTABLE_DESCRIPTOR, metadata},
};

pub(super) fn descriptors<R: Read + Seek>(
    stream: u32,
    wire: u32,
    l: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let input = 4 + locals.len() as u32;
    let value = input + 1;
    let tag = input + 2;
    for (kind, index) in metadata::CUSTOM {
        let Some(class) = l.classes.loaded(kind.name()) else {
            continue;
        };
        if locals.len() + 4 == input as usize {
            locals.extend([PAYLOAD, PAYLOAD, ValType::I32]);
        }
        let block = l.classes.load_builtin(BLOCK);
        field(wire, wire_values::MIRROR, 1, c);
        c.extend([
            W::Call(l.class_mirror(class).1),
            W::RefEq,
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::I32And,
        ]);
        field(wire, wire_values::FLAGS, 1, c);
        c.extend([
            W::I32Const(wire_values::WRITE_METHOD),
            W::I32And,
            W::I32Eqz,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        field(stream, FRAMING, 0, c);
        c.push(W::LocalSet(input));
        block::resume(block, input, c);
        c.extend([
            W::LocalGet(input),
            W::Call(block_call(stream, "read", SINGLE, l)?),
            W::LocalSet(tag),
        ]);
        put(block, block::MODE, input, [W::I32Const(0)], c);
        let read = [
            W::LocalGet(0),
            W::I32Const(0),
            W::Call(l.object_graph(Helper::Read)),
        ];
        c.extend([
            W::LocalGet(tag),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let (ty, init) = collections::constructor(
            class,
            IMMUTABLE_DESCRIPTOR,
            "([Ljava/lang/String;[Ljava/lang/Object;)V",
            l,
        )?;
        c.extend([W::StructNewDefault(ty), W::LocalTee(value)]);
        for name in ["[Ljava/lang/String;", "[Ljava/lang/Object;"] {
            c.extend(read.clone());
            let arr = l.classes.load(name)?;
            l.checked_cast(arr, input, c);
        }
        c.extend([
            W::Call(init),
            W::Else,
            W::LocalGet(tag),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        c.extend(read);
        let interface = l.classes.load_builtin(metadata::DESCRIPTOR_INTERFACE);
        l.checked_cast(interface, input, c);
        c.extend([
            W::LocalSet(value),
            W::Else,
            W::LocalGet(tag),
            W::I32Const(-1),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        fail(INVALID_OBJECT, "Invalid JMX descriptor tag", l, c);
        c.extend([
            W::End,
            null(),
            W::LocalSet(value),
            W::End,
            W::End,
            W::LocalGet(2),
            cast(class),
            W::LocalGet(value),
            W::StructSet {
                struct_type_index: class,
                field_index: index,
            },
            W::End,
        ]);
    }
    Ok(())
}

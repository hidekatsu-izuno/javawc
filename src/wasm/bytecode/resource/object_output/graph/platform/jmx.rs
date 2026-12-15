//! MBeanInfo and MBeanFeatureInfo append a tagged descriptor to their ordinary fields.
use super::*;
use crate::wasm::bytecode::language::management::jmx::{IMMUTABLE_DESCRIPTOR, metadata};

pub(super) fn descriptor<R: Read + Seek>(
    builtin: Builtin,
    stream: u32,
    target: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Option<Vec<ValType>>> {
    let Some((_, slot)) = metadata::CUSTOM
        .into_iter()
        .find(|&(kind, _)| kind == builtin)
    else {
        return Ok(None);
    };
    let immutable = l.builtin_instance(IMMUTABLE_DESCRIPTOR);
    let desc = 2;
    field(target, slot, 1, c);
    c.push(W::LocalSet(desc));
    tag(stream, 0x77, l, c)?;
    tag(stream, 1, l, c)?;
    // Only the exact platform class uses the two-array encoding.
    c.extend([
        W::LocalGet(desc),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(desc),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(l.class_mirror(immutable).1),
        W::RefEq,
        W::End,
        W::If(BlockType::Empty),
    ]);
    tag(stream, 1, l, c)?;
    for index in [0, 1] {
        let mut data = vec![];
        field(immutable, index, desc, &mut data);
        write_member(data, l, c);
    }
    c.push(W::Else);
    tag(stream, 0, l, c)?;
    write_member([W::LocalGet(desc)], l, c);
    c.push(W::End);
    tag(stream, TC_ENDBLOCKDATA, l, c)?;
    Ok(Some(vec![PAYLOAD]))
}

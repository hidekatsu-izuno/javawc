//! Read the existing JUL registry without creating logger entries.

use super::*;
use crate::wasm::bytecode::collections::Class::ArrayList;

pub(in crate::wasm::bytecode) fn lookup_registered<R: Read + Seek>(
    name: u32,
    found: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.classes.load_builtin(LOGGER);
    let registry = linker.logging_registry();
    code.extend([
        W::Call(linker.initialize(class)),
        W::GlobalGet(registry.head),
        W::LocalSet(found),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(found),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(class, NAME, found, code);
    code.extend([
        W::LocalGet(name),
        W::Call(linker.string_equals()),
        W::BrIf(1),
    ]);
    field(class, NEXT, found, code);
    code.extend([W::LocalSet(found), W::Br(0), W::End, W::End]);
}

pub(in crate::wasm::bytecode) fn registered_names<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUTPUT: u32 = 1;
    const CURRENT: u32 = 2;
    let logger = linker.classes.load_builtin(LOGGER);
    let list = Builtin::Collections(ArrayList);
    let list_type = linker.builtin_instance(list);
    let init = linker
        .construct(
            caller,
            &MethodRef {
                class: list.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            list_type,
            list_type,
        )?
        .expect("ArrayList constructor");
    let add = virtual_call(list, "add", "(Ljava/lang/Object;)Z", linker)?;
    let registry = linker.logging_registry();
    code.extend([
        W::Call(linker.initialize(logger)),
        W::StructNewDefault(list_type),
        W::LocalTee(OUTPUT),
        W::Call(init),
        W::GlobalGet(registry.head),
        W::LocalSet(CURRENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(OUTPUT),
    ]);
    field(logger, NAME, CURRENT, code);
    code.extend([W::Call(add), W::Drop]);
    field(logger, NEXT, CURRENT, code);
    code.extend([
        W::LocalSet(CURRENT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUTPUT),
    ]);
    Ok(vec![PAYLOAD; 2])
}

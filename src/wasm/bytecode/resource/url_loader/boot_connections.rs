//! The loader owns the factory's initial reference. Each lookup borrows
//! another one via Connection.open and releases it independently. The
//! receiver monitor serializes acquisition with cache invalidation.

use super::*;

const OPEN: &str =
    "()Lorg/springframework/boot/loader/net/protocol/jar/JarUrlClassLoader$Connection;";

fn connection_method<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: BOOT_CONNECTION.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(class, &method, false)?.0)
}

pub(super) fn acquire<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP: u32 = 2;
    const CONNECTION: u32 = 3;
    let cache = linker.classes.field_index(class, 0);
    let owner = linker.classes.load(BOOT_CONNECTION)?;
    let create = linker.call(
        class,
        &MethodRef {
            class: BOOT_CONNECTION.into(),
            name: "create".into(),
            descriptor: BOOT_CONNECT.into(),
        },
        false,
    )?;
    let (map, init) = class_map_constructor(linker)?;
    nonnull(1, linker, code);
    field(class, cache, 0, code);
    code.extend([
        W::LocalTee(MAP),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(map),
        W::LocalTee(MAP),
        W::Call(init),
    ]);
    store(class, cache, W::LocalGet(MAP), code);
    code.extend([
        W::End,
        W::LocalGet(MAP),
        W::LocalGet(1),
        W::Call(class_map_call(
            linker,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        W::LocalTee(CONNECTION),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(linker.initialize(owner)),
        W::LocalGet(MAP),
        W::LocalGet(1),
        W::LocalGet(1),
        W::Call(create),
        W::LocalTee(CONNECTION),
        W::Call(class_map_call(
            linker,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        )?),
        W::Drop,
        W::End,
        W::LocalGet(CONNECTION),
        W::Call(connection_method(class, "open", OPEN, linker)?),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn clear<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Older Boot releases do not ship the nested connection helper.
    if linker.classes.launcher_file(BOOT_CONNECTION).is_none() {
        return Ok(Vec::new());
    }
    const ITER: u32 = 1;
    let cache = linker.classes.field_index(class, 0);
    let collection = Builtin::Collections(collections::Class::Collection);
    let iterator = Builtin::Collections(collections::Class::Iterator);
    field(class, cache, 0, code);
    code.extend([
        W::LocalTee(ITER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    // Detach before closing. A reentrant lookup must see a fresh map.
    store(class, cache, W::RefNull(NULL_REF), code);
    code.extend([
        W::LocalGet(ITER),
        W::Call(class_map_call(
            linker,
            "values",
            "()Ljava/util/Collection;",
        )?),
        W::Call(virtual_call(
            collection,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(virtual_call(iterator, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(virtual_call(
            iterator,
            "next",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::Call(connection_method(class, "close", "()V", linker)?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

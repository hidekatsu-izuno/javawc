//! Local RMI payloads use the same object streams as the guest. Only the
//! encoded bytes survive construction. Each get() uses a new handle table.
use super::super::collections::constructor;
use super::*;

pub(in crate::wasm::bytecode) const OWNER: Builtin = builtin(Marshalled);
pub(in crate::wasm::bytecode) const FILTER: u32 = 3;
pub(super) const HASH: u32 = 0;
pub(super) const LOCATIONS: u32 = 1;
pub(super) const BYTES: u32 = 2;
const OUT: Builtin = Builtin::ObjectOutputStream;
const IN: Builtin = Builtin::ObjectInputStream;
const BUFFER: Builtin = Builtin::Document(documents::Class::ByteArrayOutput);

pub(super) fn write<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = l.classes.load("[B")?;
    let (buffer, init) = constructor(class, BUFFER, EMPTY, l)?;
    let (output, open) = constructor(class, OUT, "(Ljava/io/OutputStream;)V", l)?;
    let set = |field_index| W::StructSet {
        struct_type_index: class,
        field_index,
    };
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::I32Const(13),
        set(HASH),
        W::Return,
        W::End,
        W::StructNewDefault(buffer),
        W::LocalTee(2),
        W::Call(init),
        W::StructNewDefault(output),
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(open),
        W::LocalGet(3),
        W::LocalGet(1),
        W::Call(virtual_call(
            OUT,
            "writeObject",
            "(Ljava/lang/Object;)V",
            l,
        )?),
        W::LocalGet(3),
        W::Call(virtual_call(OUT, "flush", EMPTY, l)?),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
        W::Call(virtual_call(BUFFER, "toByteArray", "()[B", l)?),
        W::LocalTee(2),
        set(BYTES),
        // The RMI hash starts at zero and consumes signed bytes.
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(2),
        cast(bytes),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(5),
        W::I32Const(31),
        W::I32Mul,
        W::LocalGet(2),
        cast(bytes),
        W::LocalGet(4),
        W::ArrayGetS(bytes),
        W::I32Add,
        W::LocalSet(5),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(5),
        set(HASH),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, I32, I32])
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (buffer, init) = constructor(class, Builtin::ByteArrayInputStream, "([B)V", l)?;
    let (stream, open) = constructor(class, IN, "(Ljava/io/InputStream;)V", l)?;
    field(class, BYTES, 0, c);
    c.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(super::super::NULL_REF),
        W::Return,
        W::End,
        W::StructNewDefault(buffer),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(init),
        W::StructNewDefault(stream),
        W::LocalTee(1),
        W::LocalGet(2),
        W::Call(open),
    ]);
    if l.classes.target_release() >= 9 {
        field(class, FILTER, 0, c);
        c.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                IN,
                "setObjectInputFilter",
                "(Ljava/io/ObjectInputFilter;)V",
                l,
            )?),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(IN, "readObject", "()Ljava/lang/Object;", l)?),
        W::LocalGet(1),
        W::Call(virtual_call(IN, "close", EMPTY, l)?),
    ]);
    Ok(vec![PAYLOAD; 2])
}
pub(super) fn equals<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
        W::If(BlockType::Result(I32)),
    ]);
    field(class, BYTES, 0, c);
    field(class, BYTES, 1, c);
    c.extend([
        W::Call(l.call(
            class,
            &MethodRef {
                class: "java/util/Arrays".into(),
                name: "equals".into(),
                descriptor: "([B[B)Z".into(),
            },
            false,
        )?),
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    Ok(())
}

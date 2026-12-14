//! Source adapters share the host parser while preserving the Java stream identities.
use super::*;

pub(super) fn file_id<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::File,
            "toURI",
            "()Ljava/net/URI;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Http(crate::wasm::bytecode::http::Class::Uri),
            "toASCIIString",
            GET_STRING,
            linker,
        )?),
        store(class, SYSTEM_ID),
    ]);
    Ok(())
}

pub(super) fn sax_id<R: Read + Seek>(
    class: u32,
    change: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = instance(InputSource, linker);
    let local = 1 + u32::from(change);
    field(class, 1, 0, code);
    code.extend([W::LocalTee(local), W::RefIsNull, W::If(BlockType::Empty)]);
    if change {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::StructNewDefault(input),
            W::LocalTee(local),
            store(class, 1),
            W::End,
        ]);
        code.extend([
            W::LocalGet(local),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Document(InputSource),
                "setSystemId",
                SET_STRING,
                linker,
            )?),
        ]);
    } else {
        code.extend([
            NONE,
            W::Return,
            W::End,
            W::LocalGet(local),
            W::Call(virtual_call(
                Builtin::Document(InputSource),
                "getSystemId",
                GET_STRING,
                linker,
            )?),
        ]);
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn convert<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let sax = instance(SaxSource, linker);
    let stream = instance(StreamSource, linker);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(sax)),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Document(SaxSource),
            "getInputSource",
            "()Lorg/xml/sax/InputSource;",
            linker,
        )?),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(stream)),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for (name, desc) in [
        ("getInputStream", "()Ljava/io/InputStream;"),
        ("getReader", "()Ljava/io/Reader;"),
        ("getSystemId", GET_STRING),
        ("getPublicId", GET_STRING),
    ] {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Document(StreamSource),
                name,
                desc,
                linker,
            )?),
        ]);
    }
    code.extend([
        NONE,
        W::StructNew(instance(InputSource, linker)),
        W::Else,
        NONE,
        W::End,
    ]);
    Ok(())
}

pub(super) fn stax<R: Read + Seek>(
    class: u32,
    owner: Class,
    event: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    super::super::nonnull_with(1, ARGUMENT, linker, code);
    if owner == StaxResult {
        set(class, u32::from(!event), 0, 1, code);
        return Ok(vec![]);
    }
    code.push(W::LocalGet(1));
    let cursor = if event {
        code.push(W::Call(virtual_call(
            Builtin::Document(XmlEventReader),
            "peek",
            "()Ljavax/xml/stream/events/XMLEvent;",
            linker,
        )?));
        Builtin::Document(XmlEvent)
    } else {
        Builtin::Document(XmlStreamReader)
    };
    code.extend([
        W::LocalTee(2),
        W::Call(virtual_call(cursor, "getEventType", "()I", linker)?),
        W::LocalTee(3),
        W::I32Const(7),
        W::I32Ne,
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Ne,
        W::I32And,
    ]);
    reject(Builtin::IllegalStateException, linker, code);
    set(class, u32::from(!event), 0, 1, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
        W::Call(virtual_call(
            cursor,
            "getLocation",
            "()Ljavax/xml/stream/Location;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Document(XmlLocation),
            "getSystemId",
            GET_STRING,
            linker,
        )?),
        store(class, SYSTEM_ID),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn empty<R: Read + Seek>(
    class: u32,
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match owner {
        TransformSource => throw(Builtin::UnsupportedOperationException, linker, code),
        StaxSource => code.push(W::I32Const(0)),
        DomSource | SaxSource => {
            if owner == DomSource {
                field(class, 1, 0, code);
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            }
            field(class, u32::from(owner == SaxSource), 0, code);
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(1),
                W::Else,
                W::LocalGet(1),
            ]);
            if owner == DomSource {
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Document(Node),
                        "hasChildNodes",
                        "()Z",
                        linker,
                    )?),
                    W::I32Eqz,
                ]);
            } else {
                code.push(W::Call(virtual_call(
                    Builtin::Document(InputSource),
                    "isEmpty",
                    "()Z",
                    linker,
                )?));
            }
            code.push(W::End);
            return Ok(vec![PAYLOAD]);
        }
        InputSource | StreamSource => {
            for slot in [PUBLIC_ID, SYSTEM_ID] {
                field(class, slot, 0, code);
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            }
            // OpenJDK resets each stream before probing and restores a reader
            // after reading a character. An IOException means not empty.
            exceptions::open_catch(code);
            field(class, BYTE_STREAM, 0, code);
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::InputStream, "reset", "()V", linker)?),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::InputStream,
                    "available",
                    "()I",
                    linker,
                )?),
                W::I32Const(0),
                W::I32GtS,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
                W::End,
            ]);
            let reader = Builtin::Document(CharacterReader);
            let reset = virtual_call(reader, "reset", "()V", linker)?;
            field(class, CHAR_STREAM, 0, code);
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::Call(reset),
                W::LocalGet(1),
                W::Call(virtual_call(reader, "read", "()I", linker)?),
                W::LocalGet(1),
                W::Call(reset),
                W::I32Const(-1),
                W::I32Eq,
                W::Return,
            ]);
            exceptions::close_catch(code);
            code.push(W::LocalTee(1));
            let io = linker.classes.load_builtin(Builtin::IOException);
            linker.type_test(io, code);
            code.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Throw(exceptions::TAG),
                W::End,
                W::I32Const(0),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

//! Adapt a StAX source into a schema-aware DOM without round-tripping XML text.
use super::*;
use crate::wasm::{archive_runtime::stax as abi, bytecode::collections};

pub(super) const ACTIVE: u32 = 13;
const TREE: u32 = 14;
const READER: u32 = 15;
const CURSOR: u32 = 16;
const EVENT: u32 = 17;
const ITER: u32 = 18;
const ITEM: u32 = 19;
const NAME: u32 = 20;
const TEXT: u32 = 21;
const KIND: u32 = 22;
const DEPTH: u32 = 23;
const DOCUMENT: u32 = 24;
const STRING: &str = "()Ljava/lang/String;";
const NEXT: &str = "()Ljavax/xml/stream/events/XMLEvent;";
const ERROR: Builtin = Builtin::Document(SaxError);

pub(super) fn locals(params: usize, mut types: Vec<ValType>) -> Vec<ValType> {
    types.resize(ACTIVE as usize - params, PAYLOAD);
    types.extend([ValType::I32, EXTERN]);
    types.extend([PAYLOAD; 7]);
    types.extend([ValType::I32; 3]);
    types
}

fn call<R: Read + Seek>(
    class: Class,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(
        Builtin::Document(class),
        name,
        desc,
        l,
    )?))
}

fn send<R: Read + Seek>(
    kind: i32,
    api: Class,
    object: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let named = matches!(kind, abi::START_ELEMENT | abi::END_ELEMENT | 10);
    if named {
        c.extend([
            W::LocalGet(object),
            call(api, "getName", "()Ljavax/xml/namespace/QName;", l)?,
            W::LocalSet(NAME),
        ]);
    }
    c.extend([W::LocalGet(TREE), W::I32Const(kind)]);
    for slot in 0..4 {
        let getter = match (kind, slot) {
            (_, 0..=2) if named => Some((
                NAME,
                XmlQualifiedName,
                ["getPrefix", "getLocalPart", "getNamespaceURI"][slot],
            )),
            (13, 0) => Some((object, api, "getPrefix")),
            (13, 2) => Some((object, api, "getNamespaceURI")),
            (10, 3) => Some((object, api, "getValue")),
            (abi::PROCESSING_INSTRUCTION, 1) => Some((object, api, "getTarget")),
            (abi::PROCESSING_INSTRUCTION | abi::CHARACTERS, 3) => Some((object, api, "getData")),
            _ => None,
        };
        if let Some((local, class, method)) = getter {
            c.extend([
                W::LocalGet(local),
                call(class, method, STRING, l)?,
                W::LocalSet(TEXT),
            ]);
            transform::chars(TEXT, true, l, c)?;
        } else {
            c.push(NONE);
        }
    }
    c.extend([
        W::Call(l.import(Import::XmlSchemaEvent)),
        W::LocalTee(TREE),
        W::RefIsNull,
    ]);
    reject(ERROR, l, c);
    Ok(())
}

pub(super) fn read<R: Read + Seek>(
    source: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Reinitialize every source in a multi-schema compilation.
    c.extend([
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::LocalSet(TREE),
        W::I32Const(0),
        W::LocalSet(DOCUMENT),
        W::I32Const(0),
        W::LocalSet(DEPTH),
    ]);
    send(abi::START_DOCUMENT, XmlEvent, EVENT, l, c)?;
    field(source, 1, 1, c);
    c.push(W::LocalSet(CURSOR));
    field(source, 0, 1, c);
    c.extend([
        W::LocalTee(READER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(CURSOR),
        NONE,
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        NONE,
        W::StructNew(instance(XmlEventReaderImpl, l)),
        W::LocalSet(READER),
        W::End,
    ]);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(READER),
        call(XmlEventReader, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(READER),
        call(XmlEventReader, "nextEvent", NEXT, l)?,
        W::LocalTee(EVENT),
        call(XmlEvent, "getEventType", "()I", l)?,
        W::LocalSet(KIND),
    ]);
    for (kind, api) in [
        (abi::START_DOCUMENT, XmlStartDocument),
        (abi::START_ELEMENT, XmlStartElement),
        (abi::END_ELEMENT, XmlEndElement),
        (abi::CHARACTERS, XmlCharacters),
        (abi::PROCESSING_INSTRUCTION, XmlProcessingInstruction),
    ] {
        c.extend([
            W::LocalGet(KIND),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        if kind == abi::START_DOCUMENT {
            c.extend([W::I32Const(1), W::LocalSet(DOCUMENT)]);
        } else {
            send(kind, api, EVENT, l, c)?;
        }
        if kind == abi::START_ELEMENT {
            let iter = Builtin::Collections(collections::Class::Iterator);
            for (getter, ty, id) in [
                ("getNamespaces", XmlNamespace, 13),
                ("getAttributes", XmlAttribute, 10),
            ] {
                c.extend([
                    W::LocalGet(EVENT),
                    call(api, getter, "()Ljava/util/Iterator;", l)?,
                    W::LocalSet(ITER),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(ITER),
                    W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(ITER),
                    W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
                    W::LocalSet(ITEM),
                ]);
                send(id, ty, ITEM, l, c)?;
                c.extend([W::Br(0), W::End, W::End]);
            }
            c.extend([
                W::LocalGet(DEPTH),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(DEPTH),
            ]);
        } else if kind == abi::END_ELEMENT {
            c.extend([
                W::LocalGet(DEPTH),
                W::I32Const(1),
                W::I32Sub,
                W::LocalTee(DEPTH),
                W::LocalGet(DOCUMENT),
                W::I32Or,
                W::I32Eqz,
                W::BrIf(2),
            ]);
        }
        c.push(W::End);
    }
    c.extend([W::Br(0), W::End, W::End]);
    // A cursor over a subtree advances to the event following its closing tag.
    c.extend([
        W::LocalGet(CURSOR),
        W::RefIsNull,
        W::LocalGet(DOCUMENT),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CURSOR),
        call(XmlStreamReader, "hasNext", "()Z", l)?,
        W::If(BlockType::Empty),
        W::LocalGet(CURSOR),
        call(XmlStreamReader, "next", "()I", l)?,
        W::Drop,
        W::End,
        W::End,
    ]);
    send(abi::END_DOCUMENT, XmlEvent, EVENT, l, c)?;
    c.extend([W::LocalGet(TREE), W::RefAsNonNull]);
    Ok(())
}

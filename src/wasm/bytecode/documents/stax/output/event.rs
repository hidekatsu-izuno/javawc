//! Convert event objects through their Java interfaces. This also accepts
//! application-defined events that are not backed by our snapshots.
use super::*;
use crate::wasm::bytecode::collections::Class::Iterator;
const ADD: &str = "(Ljavax/xml/stream/events/XMLEvent;)V";
const ONE: &str = "(Ljava/lang/String;)V";
const TWO: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const THREE: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const FOUR: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const NAME: &str = "()Ljavax/xml/namespace/QName;";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    (name, desc): Signature,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name != "add" {
        field(class, 0, 0, c);
        c.extend((1..=l.signature(desc)?.params.len() as u32).map(W::LocalGet));
        c.push(W::Call(virtual_call(STREAM, name, desc, l)?));
        return Ok(vec![]);
    }
    if desc != ADD {
        let api = Builtin::Document(XmlEventReader);
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            W::Call(virtual_call(api, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                api,
                "nextEvent",
                "()Ljavax/xml/stream/events/XMLEvent;",
                l,
            )?),
            W::Call(virtual_call(
                Builtin::Document(XmlEventWriter),
                "add",
                ADD,
                l,
            )?),
            W::Br(0),
            W::End,
            W::End,
        ]);
        return Ok(vec![]);
    }
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Document(XmlEvent),
            "getEventType",
            "()I",
            l,
        )?),
        W::LocalSet(2),
    ]);
    for (kind, api, fields, writer, signature) in [
        (1, XmlStartElement, "", "writeStartElement", THREE),
        (2, XmlEndElement, "", "writeEndElement", "()V"),
        (
            3,
            XmlProcessingInstruction,
            "getTarget getData",
            "writeProcessingInstruction",
            TWO,
        ),
        (4, XmlCharacters, "getData", "writeCharacters", ONE),
        (5, XmlComment, "getText", "writeComment", ONE),
        (6, XmlCharacters, "getData", "writeCharacters", ONE),
        (
            7,
            XmlStartDocument,
            "getCharacterEncodingScheme getVersion",
            "writeStartDocument",
            TWO,
        ),
        (8, XmlEndDocument, "", "writeEndDocument", "()V"),
        (9, XmlEntityReference, "getName", "writeEntityRef", ONE),
        (10, XmlAttribute, "getValue", "writeAttribute", FOUR),
        (11, XmlDTD, "getDocumentTypeDeclaration", "writeDTD", ONE),
        (12, XmlCharacters, "getData", "writeCData", ONE),
        (
            13,
            XmlNamespace,
            "getPrefix getNamespaceURI",
            "writeNamespace",
            TWO,
        ),
    ] {
        let event = Builtin::Document(api);
        c.extend([
            W::LocalGet(2),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        field(class, 0, 0, c);
        if kind == 1 || kind == 10 {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(event, "getName", NAME, l)?),
                W::LocalSet(3),
            ]);
            let parts = if kind == 1 {
                ["getPrefix", "getLocalPart", "getNamespaceURI"]
            } else {
                ["getPrefix", "getNamespaceURI", "getLocalPart"]
            };
            for part in parts {
                c.extend([
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        Builtin::Document(XmlQualifiedName),
                        part,
                        STRING,
                        l,
                    )?),
                ]);
            }
        }
        for getter in fields.split_whitespace() {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(event, getter, STRING, l)?),
            ]);
        }
        if kind == 4 {
            c.extend([
                W::LocalSet(3),
                W::LocalSet(4),
                W::LocalGet(1),
                W::Call(virtual_call(event, "isCData", "()Z", l)?),
                W::If(BlockType::Empty),
                W::LocalGet(4),
                W::LocalGet(3),
                W::Call(virtual_call(STREAM, "writeCData", ONE, l)?),
                W::Return,
                W::End,
                W::LocalGet(4),
                W::LocalGet(3),
            ]);
        }
        c.push(W::Call(virtual_call(STREAM, writer, signature, l)?));
        if kind == 1 {
            let iter = Builtin::Collections(Iterator);
            for getter in ["getNamespaces", "getAttributes"] {
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(event, getter, "()Ljava/util/Iterator;", l)?),
                    W::LocalSet(3),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
                    W::Call(virtual_call(
                        Builtin::Document(XmlEventWriter),
                        "add",
                        ADD,
                        l,
                    )?),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
            }
        }
        c.extend([W::Return, W::End]);
    }
    throw(ERROR, l, c);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

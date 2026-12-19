//! Validation event handlers and the interface methods that JAXB helper
//! subclasses implement or override.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, concat::word, instant::static_call};

const GET: &str = "()Ljakarta/xml/bind/ValidationEventHandler;";
const SET: &str = "(Ljakarta/xml/bind/ValidationEventHandler;)V";
const EMPTY: BlockType = BlockType::Empty;

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (DefaultValidationEventHandler|MarshallerListener|UnmarshallerListener,"<init>","()V")=>Op::Noop,
    (DefaultValidationEventHandler,"handleEvent","(Ljakarta/xml/bind/ValidationEvent;)Z")=>Op::Handler,
    (MarshallerListener,"beforeMarshal"|"afterMarshal","(Ljava/lang/Object;)V")=>Op::Noop,
    (UnmarshallerListener,"beforeUnmarshal"|"afterUnmarshal","(Ljava/lang/Object;Ljava/lang/Object;)V")=>Op::Noop,
    (Marshaller|Unmarshaller,"getEventHandler",GET)=>Op::Abstract,
    (Marshaller|Unmarshaller,"setEventHandler",SET)=>Op::Abstract,
    (WriterImpl,"getEventHandler",GET)=>Op::Get(5),
    (ReaderImpl,"getEventHandler",GET)=>Op::Get(3),
    (WriterImpl|ReaderImpl,"setEventHandler",SET)=>Op::Handler,
    (Marshaller|Unmarshaller,"setSchema","(Ljavax/xml/validation/Schema;)V")=>Op::Abstract,
    (Marshaller|Unmarshaller,"getSchema","()Ljavax/xml/validation/Schema;")=>Op::Abstract,
    (Marshaller,"getListener","()Ljakarta/xml/bind/Marshaller$Listener;")=>Op::Abstract,
    (Marshaller,"setListener","(Ljakarta/xml/bind/Marshaller$Listener;)V")=>Op::Abstract,
    (Marshaller,"getNode","(Ljava/lang/Object;)Lorg/w3c/dom/Node;")=>Op::Abstract,
    (Marshaller,"marshal","(Ljava/lang/Object;Lorg/xml/sax/ContentHandler;)V"|"(Ljava/lang/Object;Lorg/w3c/dom/Node;)V"|"(Ljava/lang/Object;Ljavax/xml/stream/XMLEventWriter;)V")=>Op::Abstract,
    (Unmarshaller,"getListener","()Ljakarta/xml/bind/Unmarshaller$Listener;")=>Op::Abstract,
    (Unmarshaller,"setListener","(Ljakarta/xml/bind/Unmarshaller$Listener;)V")=>Op::Abstract,
    (Unmarshaller,"getProperty","(Ljava/lang/String;)Ljava/lang/Object;")=>Op::Abstract,
    (Unmarshaller,"setProperty","(Ljava/lang/String;Ljava/lang/Object;)V")=>Op::Abstract,
    (Unmarshaller,"unmarshal","(Lorg/w3c/dom/Node;)Ljava/lang/Object;"|"(Lorg/w3c/dom/Node;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;"|"(Ljavax/xml/stream/XMLEventReader;)Ljava/lang/Object;"|"(Ljavax/xml/stream/XMLEventReader;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;")=>Op::Abstract,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.name == "setEventHandler" {
        let slot = if l.classes.builtin(class) == Some(J(WriterImpl)) {
            5
        } else {
            3
        };
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::StructNewDefault(l.builtin_instance(J(DefaultValidationEventHandler))),
            W::Else,
            W::LocalGet(1),
            W::End,
            set(class, slot),
        ]);
        return Ok(vec![]);
    }
    nonnull_with(1, Builtin::IllegalArgumentException, l, c);
    let event = J(ValidationEvent);
    let loc = J(ValidationEventLocator);
    let (severity, location, url, object, node, line) = (2, 3, 4, 5, 6, 7);
    let as_string = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    let join = l.concatenate_strings(2);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(event, "getSeverity", "()I", l)?),
        W::LocalSet(severity),
        W::LocalGet(1),
        W::Call(virtual_call(
            event,
            "getLocator",
            "()Ljakarta/xml/bind/ValidationEventLocator;",
            l,
        )?),
        W::LocalTee(location),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("unavailable", l)),
        W::Else,
    ]);
    for (slot, name, desc) in [
        (url, "getURL", "()Ljava/net/URL;"),
        (object, "getObject", "()Ljava/lang/Object;"),
        (node, "getNode", "()Lorg/w3c/dom/Node;"),
        (line, "getLineNumber", "()I"),
    ] {
        c.extend([
            W::LocalGet(location),
            W::Call(virtual_call(loc, name, desc, l)?),
            W::LocalSet(slot),
        ]);
    }
    c.extend([
        W::Block(BlockType::Result(PAYLOAD)),
        W::LocalGet(url),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(line),
        W::I32Const(-1),
        W::I32Ne,
        W::I32Or,
        W::If(EMPTY),
        W::Call(word("line ", l)),
        W::LocalGet(line),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(join),
        W::LocalGet(url),
        W::RefIsNull,
        W::BrIf(1),
        W::Call(word(" of ", l)),
        W::LocalGet(url),
        W::Call(as_string),
        W::Call(l.concatenate_strings(3)),
        W::Br(1),
        W::End,
    ]);
    for (slot, prefix) in [(object, " obj: "), (node, " node: ")] {
        c.extend([
            W::LocalGet(slot),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
            W::Call(word(prefix, l)),
            W::LocalGet(slot),
            W::Call(as_string),
            W::Call(join),
            W::Br(1),
            W::End,
        ]);
    }
    let (init, out) = l.standard_output();
    c.extend([
        W::Call(word("", l)),
        W::End,
        W::End,
        W::LocalSet(location),
        W::Call(init),
        W::GlobalGet(out),
        W::Call(word("DefaultValidationEventHandler: ", l)),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (index, name) in ["[WARNING]: ", "[ERROR]: ", "[FATAL_ERROR]: "]
        .iter()
        .enumerate()
    {
        c.extend([
            W::Call(word(name, l)),
            W::LocalGet(severity),
            W::I32Const(index as i32),
            W::I32Eq,
            W::BrIf(0),
            W::Drop,
        ]);
    }
    c.extend([
        W::Call(word("null ", l)),
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(event, "getMessage", STRING, l)?),
        W::Call(as_string),
        W::Call(word(" \n     Location: ", l)),
        W::LocalGet(location),
        W::Call(l.concatenate_strings(5)),
        W::Call(virtual_call(
            Builtin::PrintStream,
            "println",
            "(Ljava/lang/String;)V",
            l,
        )?),
        W::LocalGet(severity),
        W::I32Eqz,
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

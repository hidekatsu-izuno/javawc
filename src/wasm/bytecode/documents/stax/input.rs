//! Source adapters and filters retain the original Java reader. In particular,
//! rejected events must still drive a custom parent's callbacks and exceptions.
use super::*;
const STREAM: Builtin = Builtin::Document(XmlStreamReader);
const EVENTS: Builtin = Builtin::Document(XmlEventReader);
const FACTORY_API: Builtin = Builtin::Document(XmlInputFactory);
const NEXT: &str = "()Ljavax/xml/stream/events/XMLEvent;";
const CURSOR_SOURCE: &str = "(Ljavax/xml/transform/Source;)Ljavax/xml/stream/XMLStreamReader;";
const EVENT_SOURCE: &str = "(Ljavax/xml/transform/Source;)Ljavax/xml/stream/XMLEventReader;";
const CURSOR_FILTER: &str = "(Ljavax/xml/stream/XMLStreamReader;Ljavax/xml/stream/StreamFilter;)Ljavax/xml/stream/XMLStreamReader;";
const EVENT_FILTER: &str = "(Ljavax/xml/stream/XMLEventReader;Ljavax/xml/stream/EventFilter;)Ljavax/xml/stream/XMLEventReader;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Op {
    Abstract,
    Source(bool),
    Filter(bool),
    Advance(bool),
    Event(&'static str),
    Error(u32),
    Cause,
    Message,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (XmlEventFilter, "accept", "(Ljavax/xml/stream/events/XMLEvent;)Z") => Self::Abstract,
        (XmlStreamFilter, "accept", "(Ljavax/xml/stream/XMLStreamReader;)Z") => Self::Abstract,
        (XmlReporter, "report", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljavax/xml/stream/Location;)V") => Self::Abstract,
        (XmlResolver, "resolveEntity", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;") => Self::Abstract,
        (XmlInputFactory, "createFilteredReader", CURSOR_FILTER | EVENT_FILTER) => Self::Abstract,
        (XmlInputFactoryImpl, "createFilteredReader", CURSOR_FILTER | EVENT_FILTER) => Self::Filter(descriptor == EVENT_FILTER),
        (XmlInputFactory, "createXMLStreamReader", CURSOR_SOURCE) => Self::Abstract,
        (XmlInputFactory, "createXMLEventReader", EVENT_SOURCE) => Self::Abstract,
        (XmlInputFactoryImpl, "createXMLStreamReader", CURSOR_SOURCE) => Self::Source(false),
        (XmlInputFactoryImpl, "createXMLEventReader", EVENT_SOURCE) => Self::Source(true),
        (FilteredCursor, "next" | "nextTag", "()I") => Self::Advance(name == "nextTag"),
        (FilteredEvents, "nextEvent", NEXT) => Self::Event("nextEvent"),
        (FilteredEvents, "nextTag", NEXT) => Self::Event("nextTag"),
        (FilteredEvents, "peek", NEXT) => Self::Event("peek"),
        (FilteredEvents, "next", "()Ljava/lang/Object;") => Self::Event("next"),
        (FilteredEvents, "hasNext", "()Z") => Self::Event("hasNext"),
        (XmlFactoryError, "<init>", "(Ljava/lang/Exception;)V") => Self::Error(0),
        (XmlFactoryError, "<init>", "(Ljava/lang/String;Ljava/lang/Exception;)V") => Self::Error(1),
        (XmlFactoryError, "<init>", "(Ljava/lang/Exception;Ljava/lang/String;)V") => Self::Error(2),
        (XmlFactoryError, "getException", "()Ljava/lang/Exception;") => Self::Cause,
        (XmlFactoryError, "getCause", "()Ljava/lang/Throwable;") => Self::Cause,
        (XmlFactoryError, "getMessage", STRING) => Self::Message,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Source(true) => c.extend([
                W::LocalGet(0),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    FACTORY_API,
                    "createXMLStreamReader",
                    CURSOR_SOURCE,
                    l,
                )?),
                W::Call(virtual_call(
                    FACTORY_API,
                    "createXMLEventReader",
                    "(Ljavax/xml/stream/XMLStreamReader;)Ljavax/xml/stream/XMLEventReader;",
                    l,
                )?),
            ]),
            Self::Source(false) => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(instance(StreamSource, l))),
                    W::I32Eqz,
                ]);
                streams::reject(Builtin::UnsupportedOperationException, l, c);
                let source = Builtin::Document(StreamSource);
                for (name, desc, create) in [
                    (
                        "getInputStream",
                        "()Ljava/io/InputStream;",
                        IDENTIFIED_BYTE_READER,
                    ),
                    ("getReader", "()Ljava/io/Reader;", IDENTIFIED_CHAR_READER),
                ] {
                    c.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(source, name, desc, l)?),
                        W::LocalTee(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(virtual_call(source, "getSystemId", STRING, l)?),
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            FACTORY_API,
                            "createXMLStreamReader",
                            create,
                            l,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
                throw(Builtin::Document(XmlStreamError), l, c);
                return Ok(vec![PAYLOAD]);
            }
            Self::Filter(event) => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::StructNew(instance(
                        if event {
                            FilteredEvents
                        } else {
                            FilteredCursor
                        },
                        l,
                    )),
                ]);
                if !event {
                    c.extend([
                        W::LocalSet(0),
                        W::LocalGet(2),
                        W::LocalGet(1),
                        accept_cursor(l)?,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Call(virtual_call(STREAM, "hasNext", "()Z", l)?),
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Call(virtual_call(STREAM, "next", "()I", l)?),
                        W::Drop,
                        W::End,
                        W::End,
                        W::LocalGet(0),
                    ]);
                }
            }
            Self::Advance(tag) => {
                c.push(W::Loop(BlockType::Empty));
                field(class, 0, 0, c);
                c.extend([
                    W::Call(virtual_call(STREAM, "hasNext", "()Z", l)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                field(class, 0, 0, c);
                c.extend([
                    W::Call(virtual_call(STREAM, "getEventType", "()I", l)?),
                    W::I32Const(abi::END_DOCUMENT),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::I32Const(abi::END_DOCUMENT),
                    W::Return,
                    W::End,
                ]);
                throw(Builtin::IllegalStateException, l, c);
                c.push(W::End);
                field(class, 0, 0, c);
                c.extend([
                    W::Call(virtual_call(
                        STREAM,
                        if tag { "nextTag" } else { "next" },
                        "()I",
                        l,
                    )?),
                    W::LocalSet(1),
                ]);
                field(class, 1, 0, c);
                field(class, 0, 0, c);
                c.extend([
                    accept_cursor(l)?,
                    W::I32Eqz,
                    W::BrIf(0),
                    W::End,
                    W::LocalGet(1),
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::Event(name) => return event(class, name, l, c),
            Self::Error(message) => {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(if message == 1 { 2 } else { 1 }),
                    streams::store(class, exceptions::CAUSE_FIELD),
                ]);
                if message != 0 {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(message),
                        streams::store(class, exceptions::DETAIL_FIELD),
                    ]);
                }
            }
            Self::Cause => field(class, exceptions::CAUSE_FIELD, 0, c),
            Self::Message => {
                field(class, exceptions::DETAIL_FIELD, 0, c);
                c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                field(class, exceptions::CAUSE_FIELD, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Call(virtual_call(Builtin::Throwable, "getMessage", STRING, l)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Call(l.object_class_function()),
                    W::Call(virtual_call(Builtin::Class, "toString", STRING, l)?),
                    W::LocalSet(1),
                    W::End,
                    W::End,
                    W::End,
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
fn accept_cursor<R: Read + Seek>(l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(
        Builtin::Document(XmlStreamFilter),
        "accept",
        "(Ljavax/xml/stream/XMLStreamReader;)Z",
        l,
    )?))
}
fn event<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(name, "hasNext" | "next") {
        let has = name == "hasNext";
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                EVENTS,
                if has { "peek" } else { "nextEvent" },
                NEXT,
                l,
            )?),
        ]);
        if has {
            c.extend([W::RefIsNull, W::I32Eqz]);
        }
        c.push(W::Return);
        exceptions::close_catch(c);
        c.extend([
            W::LocalTee(1),
            W::RefTestNonNull(HeapType::Concrete(instance(XmlStreamError, l))),
            W::If(BlockType::Empty),
        ]);
        if has {
            c.extend([W::I32Const(0), W::Return]);
        } else {
            throw(Builtin::NoSuchElementException, l, c);
        }
        c.extend([W::End, W::LocalGet(1), W::Throw(exceptions::TAG)]);
    } else {
        c.push(W::Loop(BlockType::Empty));
        field(class, 0, 0, c);
        if name != "peek" {
            c.extend([
                W::Call(virtual_call(EVENTS, "hasNext", "()Z", l)?),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::NoSuchElementException, l, c);
            c.push(W::End);
            field(class, 0, 0, c);
        }
        c.extend([
            W::Call(virtual_call(EVENTS, name, NEXT, l)?),
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            NO_REF,
            W::Return,
            W::End,
        ]);
        field(class, 1, 0, c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Document(XmlEventFilter),
                "accept",
                "(Ljavax/xml/stream/events/XMLEvent;)Z",
                l,
            )?),
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Return,
            W::End,
        ]);
        if name == "peek" {
            field(class, 0, 0, c);
            c.extend([
                W::Call(virtual_call(
                    Builtin::Collections(crate::wasm::bytecode::collections::Class::Iterator),
                    "next",
                    "()Ljava/lang/Object;",
                    l,
                )?),
                W::Drop,
            ]);
        }
        c.extend([W::Br(0), W::End, W::Unreachable]);
    }
    Ok(vec![PAYLOAD])
}

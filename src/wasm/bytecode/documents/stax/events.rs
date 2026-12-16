//! Event-reader adapter for fastxml cursors and application XMLStreamReaders.
use super::*;
use crate::wasm::bytecode::collections::Class as Collection;
mod encode;
mod factory;
mod snapshot;

pub(super) fn factory_signatures(
    class: Class,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    factory::Factory::operation_signatures(class)
}

pub(super) fn factory_op(class: Class, name: &str, desc: &str) -> Option<Op> {
    factory::Factory::operation(class, name, desc).map(|op| match op {
        factory::Factory::Abstract => Op::Abstract,
        _ => Op::Build(op),
    })
}
use encode::WRITE;

const CURSOR: Builtin = Builtin::Document(XmlStreamReader);
const READER: Builtin = Builtin::Document(XmlEventReader);
const EVENT: Builtin = Builtin::Document(XmlEvent);
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const NEXT: &str = "()Ljavax/xml/stream/events/XMLEvent;";
const QNAME: &str = "()Ljavax/xml/namespace/QName;";
const ITERATOR: &str = "()Ljava/util/Iterator;";
const LOCATION: &str = "()Ljavax/xml/stream/Location;";
const CONTEXT: &str = "()Ljavax/xml/namespace/NamespaceContext;";
const LOOKUP: &str = "(Ljava/lang/String;)Ljava/lang/String;";
// Reader fields
const SOURCE_READER: u32 = 0;
const PENDING: u32 = 1;
const CONSUMED: u32 = 2;
const LAST: u32 = 3;
const CLOSED: u32 = 4;
const EVENT_ALLOCATOR: u32 = 5;
// Event snapshots share the inherited layout but retain distinct Java interfaces.
const KIND: u32 = 0;
const WHERE: u32 = 1;
const NAME: u32 = 2;
const TEXT: u32 = 3;
const EXTRA: u32 = 4;
const ATTRS: u32 = 5;
const NAMESPACES: u32 = 6;
const SCOPE: u32 = 7;
const FLAGS: u32 = 8;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Op {
    Create(Option<&'static str>),
    Peek,
    Next,
    HasNext,
    Close,
    Property,
    Remove,
    Scan(bool),
    Field(u32),
    Is(i32),
    As(i32),
    Flag(i32),
    Null,
    Build(factory::Factory),
    Iterator(u32),
    Attribute,
    NamespaceUri,
    DefaultNamespace,
    SystemId,
    Write,
    Abstract,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (XmlEvent | XmlEventImpl, "writeAsEncodedUnicode", WRITE) => Self::Write,
        (XmlInputFactory | XmlInputFactoryImpl, "createXMLEventReader", "(Ljava/io/Reader;)Ljavax/xml/stream/XMLEventReader;") => if class == XmlInputFactory { Self::Abstract } else { Self::Create(Some(CHAR_READER)) },
        (XmlInputFactory | XmlInputFactoryImpl, "createXMLEventReader", "(Ljava/io/InputStream;)Ljavax/xml/stream/XMLEventReader;") => if class == XmlInputFactory { Self::Abstract } else { Self::Create(Some(BYTE_READER)) },
        (XmlInputFactory | XmlInputFactoryImpl, "createXMLEventReader", "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/xml/stream/XMLEventReader;") => if class == XmlInputFactory { Self::Abstract } else { Self::Create(Some(ENCODED_READER)) },
        (XmlInputFactory | XmlInputFactoryImpl, "createXMLEventReader", "(Ljava/lang/String;Ljava/io/Reader;)Ljavax/xml/stream/XMLEventReader;") => if class == XmlInputFactory { Self::Abstract } else { Self::Create(Some(IDENTIFIED_CHAR_READER)) },
        (XmlInputFactory | XmlInputFactoryImpl, "createXMLEventReader", "(Ljava/lang/String;Ljava/io/InputStream;)Ljavax/xml/stream/XMLEventReader;") => if class == XmlInputFactory { Self::Abstract } else { Self::Create(Some(IDENTIFIED_BYTE_READER)) },
        (XmlInputFactory | XmlInputFactoryImpl, "createXMLEventReader", "(Ljavax/xml/stream/XMLStreamReader;)Ljavax/xml/stream/XMLEventReader;") => if class == XmlInputFactory { Self::Abstract } else { Self::Create(None) },
        (XmlEvent | XmlEventImpl, "isStartElement", "()Z") => Self::Is(1),
        (XmlEvent | XmlEventImpl, "asStartElement", "()Ljavax/xml/stream/events/StartElement;") => Self::As(1),
        (XmlEvent | XmlEventImpl, "isEndElement", "()Z") => Self::Is(2),
        (XmlEvent | XmlEventImpl, "asEndElement", "()Ljavax/xml/stream/events/EndElement;") => Self::As(2),
        (XmlEvent | XmlEventImpl, "isProcessingInstruction", "()Z") => Self::Is(3),
        (XmlEvent | XmlEventImpl, "isCharacters", "()Z") => Self::Is(4),
        (XmlEvent | XmlEventImpl, "asCharacters", "()Ljavax/xml/stream/events/Characters;") => Self::As(4),
        (XmlEvent | XmlEventImpl, "isStartDocument", "()Z") => Self::Is(7),
        (XmlEvent | XmlEventImpl, "isEndDocument", "()Z") => Self::Is(8),
        (XmlEvent | XmlEventImpl, "isEntityReference", "()Z") => Self::Is(9),
        (XmlEvent | XmlEventImpl, "isAttribute", "()Z") => Self::Is(10),
        (XmlEvent | XmlEventImpl, "isNamespace", "()Z") => Self::Is(13),
        (XmlEventReader | XmlEventReaderImpl, "nextEvent", NEXT) => Self::Next,
        (XmlEventReader | XmlEventReaderImpl, "peek", NEXT) => Self::Peek,
        (XmlEventReader | XmlEventReaderImpl, "hasNext", "()Z") => Self::HasNext,
        (XmlEventReader | XmlEventReaderImpl, "close", "()V") => Self::Close,
        (XmlEventReader | XmlEventReaderImpl, "getProperty", GET_PROPERTY) => Self::Property,
        (XmlEventReader | XmlEventReaderImpl, "getElementText", STRING) => Self::Scan(true),
        (XmlEventReader | XmlEventReaderImpl, "nextTag", NEXT) => Self::Scan(false),
        (XmlEventReaderImpl, "next", "()Ljava/lang/Object;") => Self::Next,
        (XmlEventReaderImpl, "remove", "()V") => Self::Remove,
        (XmlEvent | XmlEventImpl, "getEventType", "()I") => Self::Field(KIND),
        (XmlEvent | XmlEventImpl, "getLocation", LOCATION) => Self::Field(WHERE),
        (XmlEvent | XmlEventImpl, "getSchemaType", QNAME) => Self::Null,
        (XmlStartElement | XmlStartElementImpl | XmlEndElement | XmlEndElementImpl | XmlAttribute | XmlAttributeImpl | XmlNamespaceImpl, "getName", QNAME) => Self::Field(NAME),
        (XmlStartElement | XmlStartElementImpl, "getAttributes", ITERATOR) => Self::Iterator(ATTRS),
        (XmlStartElement | XmlStartElementImpl | XmlEndElement | XmlEndElementImpl, "getNamespaces", ITERATOR) => Self::Iterator(NAMESPACES),
        (XmlStartElement | XmlStartElementImpl, "getNamespaceContext", CONTEXT) => Self::Field(SCOPE),
        (XmlStartElement | XmlStartElementImpl, "getNamespaceURI", LOOKUP) => Self::NamespaceUri,
        (XmlStartElement | XmlStartElementImpl, "getAttributeByName", "(Ljavax/xml/namespace/QName;)Ljavax/xml/stream/events/Attribute;") => Self::Attribute,
        (XmlCharacters | XmlCharactersImpl | XmlProcessingInstruction | XmlProcessingInstructionImpl, "getData", STRING) => Self::Field(TEXT),
        (XmlCharacters | XmlCharactersImpl, "isWhiteSpace", "()Z") => Self::Flag(1),
        (XmlCharacters | XmlCharactersImpl, "isCData", "()Z") => Self::Flag(2),
        (XmlCharacters | XmlCharactersImpl, "isIgnorableWhiteSpace", "()Z") => Self::Flag(4),
        (XmlEntityReferenceImpl, "getName", STRING) => Self::Field(TEXT),
        (XmlEntityReferenceImpl, "getDeclaration", "()Ljavax/xml/stream/events/EntityDeclaration;") => Self::Field(EXTRA),
        (XmlDTDImpl, "getDocumentTypeDeclaration", STRING) => Self::Field(TEXT),
        (XmlDTDImpl, "getProcessedDTD", "()Ljava/lang/Object;") => Self::Null,
        (XmlDTDImpl, "getEntities" | "getNotations", "()Ljava/util/List;") => Self::Null,
        (XmlComment | XmlCommentImpl, "getText", STRING) => Self::Field(TEXT),
        (XmlProcessingInstruction | XmlProcessingInstructionImpl, "getTarget", STRING) => Self::Field(EXTRA),
        (XmlAttribute | XmlAttributeImpl | XmlNamespaceImpl, "getValue", STRING) => Self::Field(TEXT),
        (XmlAttribute | XmlAttributeImpl, "getDTDType", STRING) => Self::Field(EXTRA),
        (XmlNamespaceImpl, "getDTDType", STRING) => Self::Field(ATTRS),
        (XmlAttribute | XmlAttributeImpl | XmlNamespaceImpl, "isSpecified", "()Z") => Self::Flag(1),
        (XmlNamespace | XmlNamespaceImpl, "getPrefix", STRING) => Self::Field(EXTRA),
        (XmlNamespace | XmlNamespaceImpl, "getNamespaceURI", STRING) => Self::Field(TEXT),
        (XmlNamespace | XmlNamespaceImpl, "isDefaultNamespaceDeclaration", "()Z") => Self::DefaultNamespace,
        (XmlStartDocument | XmlStartDocumentImpl, "getSystemId", STRING) => Self::SystemId,
        (XmlStartDocument | XmlStartDocumentImpl, "getVersion", STRING) => Self::Field(TEXT),
        (XmlStartDocument | XmlStartDocumentImpl, "getCharacterEncodingScheme", STRING) => Self::Field(EXTRA),
        (XmlStartDocument | XmlStartDocumentImpl, "encodingSet", "()Z") => Self::Flag(1),
        (XmlStartDocument | XmlStartDocumentImpl, "isStandalone", "()Z") => Self::Flag(2),
        (XmlStartDocument | XmlStartDocumentImpl, "standaloneSet", "()Z") => Self::Flag(4),
        (XmlEntityReference | XmlEntityDeclaration | XmlNotationDeclaration, "getName", STRING) => Self::Abstract,
        (XmlEntityDeclaration | XmlNotationDeclaration, "getSystemId" | "getPublicId", STRING) => Self::Abstract,
        (XmlEntityDeclaration, "getReplacementText" | "getNotationName" | "getBaseURI", STRING) => Self::Abstract,
        (XmlEntityReference, "getDeclaration", "()Ljavax/xml/stream/events/EntityDeclaration;") => Self::Abstract,
        (XmlDTD, "getDocumentTypeDeclaration", STRING) => Self::Abstract,
        (XmlDTD, "getProcessedDTD", "()Ljava/lang/Object;") => Self::Abstract,
        (XmlDTD, "getEntities" | "getNotations", "()Ljava/util/List;") => Self::Abstract,
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Write => return encode::emit(class, linker, code),
            Self::Abstract => code.push(W::Unreachable),
            Self::Create(desc) => {
                nonnull(1, linker, code);
                if let Some(desc) = desc {
                    code.extend([W::LocalGet(0), W::LocalGet(1)]);
                    if desc != CHAR_READER && desc != BYTE_READER {
                        code.push(W::LocalGet(2));
                    }
                    code.push(W::Call(virtual_call(
                        Builtin::Document(XmlInputFactory),
                        "createXMLStreamReader",
                        desc,
                        linker,
                    )?));
                } else {
                    code.push(W::LocalGet(1));
                }
                // The allocator belongs to the source cursor, even when a
                // different factory wraps it. Prime the first custom event now.
                code.extend([
                    W::LocalTee(1),
                    NO_REF,
                    W::I32Const(0),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::Call(concat::word(ALLOCATOR, linker)),
                    W::Call(virtual_call(CURSOR, "getProperty", GET_PROPERTY, linker)?),
                    W::StructNew(instance(XmlEventReaderImpl, linker)),
                    W::LocalSet(1),
                ]);
                field(
                    instance(XmlEventReaderImpl, linker),
                    EVENT_ALLOCATOR,
                    1,
                    code,
                );
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(virtual_call(READER, "peek", NEXT, linker)?),
                    W::Drop,
                    W::End,
                    W::LocalGet(1),
                ]);
            }
            Self::Close => {
                field(class, SOURCE_READER, 0, code);
                code.push(W::Call(virtual_call(CURSOR, "close", "()V", linker)?));
                set(class, CLOSED, W::I32Const(1), code);
                set(class, PENDING, NO_REF, code);
            }
            Self::Property => {
                field(class, SOURCE_READER, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(CURSOR, "getProperty", GET_PROPERTY, linker)?),
                ]);
            }
            Self::Remove => throw(Builtin::UnsupportedOperationException, linker, code),
            Self::HasNext => {
                field(class, CLOSED, 0, code);
                code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
                field(class, CONSUMED, 0, code);
                code.push(W::If(BlockType::Result(ValType::I32)));
                field(class, SOURCE_READER, 0, code);
                code.extend([
                    W::Call(virtual_call(CURSOR, "hasNext", "()Z", linker)?),
                    W::Else,
                    W::I32Const(1),
                    W::End,
                ]);
            }
            Self::Peek => {
                field(class, PENDING, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::Call(virtual_call(READER, "hasNext", "()Z", linker)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    NO_REF,
                    W::Return,
                    W::End,
                ]);
                field(class, SOURCE_READER, 0, code);
                code.push(W::LocalSet(1));
                field(class, CONSUMED, 0, code);
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Call(virtual_call(CURSOR, "next", "()I", linker)?),
                    W::Drop,
                    W::End,
                ]);
                set(class, CONSUMED, W::I32Const(0), code);
                field(class, EVENT_ALLOCATOR, 0, code);
                code.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                ]);
                field(class, EVENT_ALLOCATOR, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Document(XmlEventAllocator),
                        "allocate",
                        "(Ljavax/xml/stream/XMLStreamReader;)Ljavax/xml/stream/events/XMLEvent;",
                        linker,
                    )?),
                    W::LocalTee(1),
                    streams::store(class, PENDING),
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                ]);
                return snapshot::capture(class, linker, code);
            }
            Self::Next => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(READER, "peek", NEXT, linker)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NoSuchElementException, linker, code);
                code.push(W::End);
                set(class, PENDING, NO_REF, code);
                set(class, CONSUMED, W::I32Const(1), code);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::Call(virtual_call(EVENT, "getEventType", "()I", linker)?),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: LAST,
                    },
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Scan(text) => return scan(text, class, linker, code),
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Is(kind) | Self::As(kind) => {
                field(class, KIND, 0, code);
                code.extend([W::I32Const(kind), W::I32Eq]);
                if matches!(self, Self::As(_)) {
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    throw(Builtin::ClassCastException, linker, code);
                    code.extend([W::End, W::LocalGet(0)]);
                }
            }
            Self::Flag(mask) => {
                field(class, FLAGS, 0, code);
                code.extend([W::I32Const(mask), W::I32And, W::I32Eqz, W::I32Eqz]);
            }
            Self::Null => code.push(NO_REF),
            Self::Build(factory) => return factory.emit(class, linker, code),
            Self::Iterator(slot) => {
                field(class, slot, 0, code);
                code.push(W::Call(virtual_call(LIST, "iterator", ITERATOR, linker)?));
            }
            Self::Attribute => {
                field(class, ATTRS, 0, code);
                code.extend([
                    W::LocalSet(2),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(2),
                    W::Call(virtual_call(LIST, "size", "()I", linker)?),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?),
                    W::LocalTee(3),
                    W::Call(virtual_call(
                        Builtin::Document(XmlAttribute),
                        "getName",
                        QNAME,
                        linker,
                    )?),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Document(XmlQualifiedName),
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::Return,
                    W::End,
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(0),
                    W::End,
                    W::End,
                    NO_REF,
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::NamespaceUri => {
                let qname = Builtin::Document(XmlQualifiedName);
                field(class, NAME, 0, code);
                code.extend([
                    W::Call(virtual_call(qname, "getPrefix", STRING, linker)?),
                    W::LocalGet(1),
                    W::Call(linker.string_equals()),
                    W::If(BlockType::Empty),
                ]);
                field(class, NAME, 0, code);
                code.extend([
                    W::Call(virtual_call(qname, "getNamespaceURI", STRING, linker)?),
                    W::Return,
                    W::End,
                ]);
                field(class, SCOPE, 0, code);
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    NO_REF,
                    W::Return,
                    W::End,
                ]);
                field(class, SCOPE, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Document(XmlNamespaceContext),
                        "getNamespaceURI",
                        LOOKUP,
                        linker,
                    )?),
                ]);
            }
            Self::DefaultNamespace => {
                field(class, EXTRA, 0, code);
                code.extend([
                    W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
                    W::I32Eqz,
                ]);
            }
            Self::SystemId => {
                field(class, WHERE, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::Document(XmlLocation),
                    "getSystemId",
                    STRING,
                    linker,
                )?));
            }
        }
        Ok(vec![])
    }
}

fn set(class: u32, slot: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}

fn scan<R: Read + Seek>(
    text: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if text {
        field(class, LAST, 0, code);
        code.extend([
            W::I32Const(abi::START_ELEMENT),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::Document(XmlStreamError), linker, code);
        code.extend([W::End, W::Call(concat::word("", linker)), W::LocalSet(2)]);
    }
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(READER, "nextEvent", NEXT, linker)?),
        W::LocalSet(1),
    ]);
    for kind in [
        abi::START_ELEMENT,
        abi::END_ELEMENT,
        abi::CHARACTERS,
        abi::END_DOCUMENT,
    ] {
        field(class, LAST, 0, code);
        code.extend([W::I32Const(kind), W::I32Eq, W::If(BlockType::Empty)]);
        match kind {
            abi::CHARACTERS => {
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        EVENT,
                        "asCharacters",
                        "()Ljavax/xml/stream/events/Characters;",
                        linker,
                    )?),
                    W::LocalSet(1),
                ]);
                let chars = Builtin::Document(XmlCharacters);
                if text {
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(1),
                        W::Call(virtual_call(chars, "getData", STRING, linker)?),
                        W::Call(linker.concatenate_strings(2)),
                        W::LocalSet(2),
                    ]);
                } else {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(chars, "isWhiteSpace", "()Z", linker)?),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::Document(XmlStreamError), linker, code);
                    code.push(W::End);
                }
            }
            abi::END_ELEMENT => code.extend([W::LocalGet(if text { 2 } else { 1 }), W::Return]),
            abi::START_ELEMENT if !text => code.extend([W::LocalGet(1), W::Return]),
            _ => throw(Builtin::Document(XmlStreamError), linker, code),
        }
        code.push(W::End);
    }
    code.extend([W::Br(0), W::End, W::Unreachable]);
    Ok(vec![PAYLOAD; 2])
}

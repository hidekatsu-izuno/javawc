//! Java XMLStreamReader methods backed by the archive runtime cursor.

mod events;
mod factory;
mod input;
mod metadata;
mod output;
mod qname;
mod util;

use super::*;
use crate::wasm::{
    archive_runtime::stax as abi,
    bytecode::{arrays::ARRAY_HEAP, boxing::Primitive, concat, link::NULL_REF},
};

const FACTORY: &str = "()Ljavax/xml/stream/XMLInputFactory;";
const CHAR_READER: &str = "(Ljava/io/Reader;)Ljavax/xml/stream/XMLStreamReader;";
const BYTE_READER: &str = "(Ljava/io/InputStream;)Ljavax/xml/stream/XMLStreamReader;";
const ENCODED_READER: &str =
    "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/xml/stream/XMLStreamReader;";
const IDENTIFIED_CHAR_READER: &str =
    "(Ljava/lang/String;Ljava/io/Reader;)Ljavax/xml/stream/XMLStreamReader;";
const IDENTIFIED_BYTE_READER: &str =
    "(Ljava/lang/String;Ljava/io/InputStream;)Ljavax/xml/stream/XMLStreamReader;";
const GET_PROPERTY: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const SET_PROPERTY: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const INDEXED_STRING: &str = "(I)Ljava/lang/String;";
const READ_CALLBACK: &str =
    "(Ljavawc/internal/FastXmlStreamReader;Ljava/lang/Object;I)Ljava/lang/Throwable;";
const ALLOCATOR: &str = "javax.xml.stream.allocator";
const COALESCING: &str = "javax.xml.stream.isCoalescing";
const NAMESPACE_AWARE: &str = "javax.xml.stream.isNamespaceAware";

const HANDLE: u32 = 0;
const SOURCE: u32 = 1;
const SCRATCH: u32 = 2;
const SYSTEM_ID: u32 = 4;
const NO_REF: W<'static> = W::RefNull(NULL_REF);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    NamedFactory(Class),
    Factory(u16),
    EventFactory(u16),
    OutputFactory(u16),
    Output(output::Op),
    Constructor,
    FactoryProperty(Property),
    ReaderProperty,
    SetCallback(u32),
    Input(input::Op),
    Create(bool, SourceInfo),
    Advance(i32),
    Read,
    Close,
    Integer(i32, bool),
    IsEvent(i32),
    TextStart,
    Text(i32, Arguments),
    TextCharacters,
    CopyText,
    Require,
    LocatedError(bool),
    NestedException,
    Name(bool),
    Location,
    Context,
    Prefixes,
    Field(u32),
    Null,
    QName(qname::Method),
    Events(events::Op),
    Delegate(util::Delegate),
}

#[derive(Clone, Copy)]
pub(super) enum SourceInfo {
    Default,
    Encoding,
    SystemId,
}

#[derive(Clone, Copy)]
pub(super) enum Arguments {
    None,
    Index,
    Prefix,
    Attribute,
    Require,
}

#[derive(Clone, Copy)]
pub(super) enum Property {
    Supports,
    Get,
    Set,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (XmlEventAllocator, "newInstance", "()Ljavax/xml/stream/util/XMLEventAllocator;") => Self::Abstract,
        (XmlEventAllocator, "allocate", "(Ljavax/xml/stream/XMLStreamReader;)Ljavax/xml/stream/events/XMLEvent;") => Self::Abstract,
        (XmlEventAllocator, "allocate", "(Ljavax/xml/stream/XMLStreamReader;Ljavax/xml/stream/util/XMLEventConsumer;)V") => Self::Abstract,
        (XmlInputFactory, "newFactory" | "newInstance", "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljavax/xml/stream/XMLInputFactory;") => Self::NamedFactory(XmlInputFactory),
        (XmlOutputFactory, "newInstance", "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljavax/xml/stream/XMLInputFactory;") => Self::NamedFactory(XmlInputFactory),
        (XmlOutputFactory, "newFactory", "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljavax/xml/stream/XMLOutputFactory;") => Self::NamedFactory(XmlOutputFactory),
        (XmlEventFactory, "newFactory" | "newInstance", "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljavax/xml/stream/XMLEventFactory;") => Self::NamedFactory(XmlEventFactory),
        (XmlEventFactory, "newFactory" | "newInstance", "()Ljavax/xml/stream/XMLEventFactory;") => Self::EventFactory(8),
        (XmlEventFactory, "newDefaultFactory", "()Ljavax/xml/stream/XMLEventFactory;") => Self::EventFactory(9),
        (XmlOutputFactory, "newFactory" | "newInstance", "()Ljavax/xml/stream/XMLOutputFactory;") => Self::OutputFactory(8),
        (XmlOutputFactory, "newDefaultFactory", "()Ljavax/xml/stream/XMLOutputFactory;") => Self::OutputFactory(9),
        (XmlOutputFactory | XmlEventFactory | XmlInputFactory, "<init>", "()V") => Self::Constructor,
        (XmlInputFactory, "newFactory" | "newInstance", FACTORY) => Self::Factory(8),
        (XmlInputFactory, "newDefaultFactory", FACTORY) => Self::Factory(9),
        (XmlInputFactory, "createXMLStreamReader", CHAR_READER | BYTE_READER | ENCODED_READER | IDENTIFIED_CHAR_READER | IDENTIFIED_BYTE_READER) => Self::Abstract,
        (XmlInputFactoryImpl, "createXMLStreamReader", CHAR_READER) => Self::Create(true, SourceInfo::Default),
        (XmlInputFactoryImpl, "createXMLStreamReader", BYTE_READER) => Self::Create(false, SourceInfo::Default),
        (XmlInputFactoryImpl, "createXMLStreamReader", ENCODED_READER) => Self::Create(false, SourceInfo::Encoding),
        (XmlInputFactoryImpl, "createXMLStreamReader", IDENTIFIED_CHAR_READER) => Self::Create(true, SourceInfo::SystemId),
        (XmlInputFactoryImpl, "createXMLStreamReader", IDENTIFIED_BYTE_READER) => Self::Create(false, SourceInfo::SystemId),
        (XmlInputFactory, "getXMLReporter", "()Ljavax/xml/stream/XMLReporter;") => Self::Abstract,
        (XmlInputFactory, "setXMLReporter", "(Ljavax/xml/stream/XMLReporter;)V") => Self::Abstract,
        (XmlInputFactory, "getXMLResolver", "()Ljavax/xml/stream/XMLResolver;") => Self::Abstract,
        (XmlInputFactory, "setXMLResolver", "(Ljavax/xml/stream/XMLResolver;)V") => Self::Abstract,
        (XmlInputFactoryImpl, "getXMLReporter", "()Ljavax/xml/stream/XMLReporter;") => Self::Field(2),
        (XmlInputFactoryImpl, "setXMLReporter", "(Ljavax/xml/stream/XMLReporter;)V") => Self::SetCallback(2),
        (XmlInputFactoryImpl, "getXMLResolver", "()Ljavax/xml/stream/XMLResolver;") => Self::Field(3),
        (XmlInputFactoryImpl, "setXMLResolver", "(Ljavax/xml/stream/XMLResolver;)V") => Self::SetCallback(3),
        (XmlInputFactory, "getEventAllocator", "()Ljavax/xml/stream/util/XMLEventAllocator;") => Self::Abstract,
        (XmlInputFactory, "setEventAllocator", "(Ljavax/xml/stream/util/XMLEventAllocator;)V") => Self::Abstract,
        (XmlInputFactoryImpl, "getEventAllocator", "()Ljavax/xml/stream/util/XMLEventAllocator;") => Self::Field(1),
        (XmlInputFactoryImpl, "setEventAllocator", "(Ljavax/xml/stream/util/XMLEventAllocator;)V") => Self::SetCallback(1),
        (XmlInputFactory, "isPropertySupported", "(Ljava/lang/String;)Z") => Self::Abstract,
        (XmlInputFactory, "getProperty", GET_PROPERTY) => Self::Abstract,
        (XmlInputFactory, "setProperty", SET_PROPERTY) => Self::Abstract,
        (XmlInputFactoryImpl, "isPropertySupported", "(Ljava/lang/String;)Z") => Self::FactoryProperty(Property::Supports),
        (XmlInputFactoryImpl, "getProperty", GET_PROPERTY) => Self::FactoryProperty(Property::Get),
        (XmlInputFactoryImpl, "setProperty", SET_PROPERTY) => Self::FactoryProperty(Property::Set),
        (XmlStreamReader | XmlStreamReaderImpl, "getProperty", GET_PROPERTY) => Self::ReaderProperty,
        (XmlStreamReader | XmlStreamReaderImpl, "next", "()I") => Self::Advance(abi::NEXT),
        (XmlStreamReader | XmlStreamReaderImpl, "nextTag", "()I") => Self::Advance(abi::NEXT_TAG),
        (XmlStreamReader | XmlStreamReaderImpl, "getElementText", STRING) => Self::Advance(abi::ELEMENT_TEXT),
        (XmlStreamReader | XmlStreamReaderImpl, "close", "()V") => Self::Close,
        (XmlStreamReader | XmlStreamReaderImpl, "getEventType", "()I") => Self::Integer(abi::EVENT, false),
        (XmlStreamReader | XmlStreamReaderImpl, "hasNext", "()Z") => Self::Integer(abi::HAS_NEXT, false),
        (XmlStreamReader | XmlStreamReaderImpl, "hasName", "()Z") => Self::Integer(abi::HAS_NAME, false),
        (XmlStreamReader | XmlStreamReaderImpl, "hasText", "()Z") => Self::Integer(abi::HAS_TEXT, false),
        (XmlStreamReader | XmlStreamReaderImpl, "isWhiteSpace", "()Z") => Self::Integer(abi::WHITE_SPACE, false),
        (XmlStreamReader | XmlStreamReaderImpl, "isStartElement", "()Z") => Self::IsEvent(abi::START_ELEMENT),
        (XmlStreamReader | XmlStreamReaderImpl, "isEndElement", "()Z") => Self::IsEvent(abi::END_ELEMENT),
        (XmlStreamReader | XmlStreamReaderImpl, "isCharacters", "()Z") => Self::IsEvent(abi::CHARACTERS),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributeCount", "()I") => Self::Integer(abi::ATTRIBUTE_COUNT, false),
        (XmlStreamReader | XmlStreamReaderImpl, "getNamespaceCount", "()I") => Self::Integer(abi::NAMESPACE_COUNT, false),
        (XmlStreamReader | XmlStreamReaderImpl, "getTextLength", "()I") => Self::Integer(abi::TEXT_LENGTH, false),
        (XmlStreamReader | XmlStreamReaderImpl, "getTextStart", "()I") => Self::TextStart,
        (XmlStreamReader | XmlStreamReaderImpl, "isStandalone", "()Z") => Self::Integer(abi::STANDALONE, false),
        (XmlStreamReader | XmlStreamReaderImpl, "standaloneSet", "()Z") => Self::Integer(abi::STANDALONE_SET, false),
        (XmlStreamReader | XmlStreamReaderImpl, "isAttributeSpecified", "(I)Z") => Self::Integer(abi::ATTRIBUTE_SPECIFIED, true),
        (XmlStreamReader | XmlStreamReaderImpl, "getText", STRING) => Self::Text(abi::TEXT, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getTextCharacters", "()[C") => Self::TextCharacters,
        (XmlStreamReader | XmlStreamReaderImpl, "getTextCharacters", "(I[CII)I") => Self::CopyText,
        (XmlStreamReader | XmlStreamReaderImpl, "require", "(ILjava/lang/String;Ljava/lang/String;)V") => Self::Require,
        (XmlStreamReader | XmlStreamReaderImpl, "getLocalName", STRING) => Self::Text(abi::LOCAL_NAME, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getPrefix", STRING) => Self::Text(abi::PREFIX, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getNamespaceURI", STRING) => Self::Text(abi::URI, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getNamespaceURI", "(Ljava/lang/String;)Ljava/lang/String;") => Self::Text(abi::SCOPE_URI, Arguments::Prefix),
        (XmlStreamReader | XmlStreamReaderImpl, "getNamespacePrefix", INDEXED_STRING) => Self::Text(abi::DECL_PREFIX, Arguments::Index),
        (XmlStreamReader | XmlStreamReaderImpl, "getNamespaceURI", INDEXED_STRING) => Self::Text(abi::DECL_URI, Arguments::Index),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributeLocalName", INDEXED_STRING) => Self::Text(abi::ATTR_LOCAL_NAME, Arguments::Index),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributePrefix", INDEXED_STRING) => Self::Text(abi::ATTR_PREFIX, Arguments::Index),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributeNamespace", INDEXED_STRING) => Self::Text(abi::ATTR_URI, Arguments::Index),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributeValue", INDEXED_STRING) => Self::Text(abi::ATTR_VALUE, Arguments::Index),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributeType", INDEXED_STRING) => Self::Text(abi::ATTR_TYPE, Arguments::Index),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributeValue", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;") => Self::Text(abi::ATTR_LOOKUP, Arguments::Attribute),
        (XmlStreamReader | XmlStreamReaderImpl, "getPITarget", STRING) => Self::Text(abi::PI_TARGET, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getPIData", STRING) => Self::Text(abi::PI_DATA, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getEncoding", STRING) => Self::Text(abi::ENCODING, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getCharacterEncodingScheme", STRING) => Self::Text(abi::ENCODING_SCHEME, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getVersion", STRING) => Self::Text(abi::VERSION, Arguments::None),
        (XmlStreamReader | XmlStreamReaderImpl, "getName", "()Ljavax/xml/namespace/QName;") => Self::Name(false),
        (XmlStreamReader | XmlStreamReaderImpl, "getAttributeName", "(I)Ljavax/xml/namespace/QName;") => Self::Name(true),
        (XmlStreamReader | XmlStreamReaderImpl, "getLocation", "()Ljavax/xml/stream/Location;") => Self::Location,
        (XmlStreamReader | XmlStreamReaderImpl, "getNamespaceContext", "()Ljavax/xml/namespace/NamespaceContext;") => Self::Context,
        (XmlLocation | XmlLocationImpl, "getSystemId", STRING) => Self::Field(0),
        (XmlLocation | XmlLocationImpl, "getLineNumber", "()I") => Self::Field(1),
        (XmlLocation | XmlLocationImpl, "getColumnNumber", "()I") => Self::Field(2),
        (XmlLocation | XmlLocationImpl, "getCharacterOffset", "()I") => Self::Field(3),
        (XmlLocation | XmlLocationImpl, "getPublicId", STRING) => Self::Null,
        (XmlNamespaceContext | XmlNamespaceContextImpl, "getNamespaceURI", "(Ljava/lang/String;)Ljava/lang/String;") => Self::Text(abi::SCOPE_URI, Arguments::Prefix),
        (XmlNamespaceContext | XmlNamespaceContextImpl, "getPrefix", "(Ljava/lang/String;)Ljava/lang/String;") => Self::Text(abi::SCOPE_PREFIX, Arguments::Prefix),
        (XmlNamespaceContext | XmlNamespaceContextImpl, "getPrefixes", "(Ljava/lang/String;)Ljava/util/Iterator;") => Self::Prefixes,
        (XmlStreamReaderImpl, "readInput", READ_CALLBACK) => Self::Read,
        (XmlStreamError, "<init>", "(Ljava/lang/String;Ljavax/xml/stream/Location;)V") => Self::LocatedError(false),
        (XmlStreamError, "<init>", "(Ljava/lang/String;Ljavax/xml/stream/Location;Ljava/lang/Throwable;)V") => Self::LocatedError(true),
        (XmlStreamError, "getNestedException", "()Ljava/lang/Throwable;") => Self::NestedException,
        (XmlStreamError, "getLocation", "()Ljavax/xml/stream/Location;") => Self::Field(5),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let method = Self::operation(class, name, descriptor)
            .or_else(|| output::find(class, name, descriptor).map(Self::Output))
            .or_else(|| input::Op::operation(class, name, descriptor).map(Self::Input))
            .or_else(|| util::find(class, name, descriptor).map(Self::Delegate))
            .or_else(|| events::factory_op(class, name, descriptor).map(Self::Events))
            .or_else(|| events::Op::operation(class, name, descriptor).map(Self::Events))
            .or_else(|| qname::Method::operation(class, name, descriptor).map(Self::QName))?;
        Some(if class.access() & INTERFACE == 0 {
            method
        } else {
            Self::Abstract
        })
    }

    pub(super) fn qname_signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        qname::Method::operation_signatures(class)
            .chain(events::Op::operation_signatures(class))
            .chain(events::factory_signatures(class))
            .chain(util::signatures(class))
            .chain(input::Op::operation_signatures(class))
            .chain(output::signatures(class))
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract
            | Self::Output(output::Op::Abstract)
            | Self::Input(input::Op::Abstract)
            | Self::Events(events::Op::Abstract) => PUBLIC | ABSTRACT,
            Self::NamedFactory(_) | Self::OutputFactory(_) | Self::Factory(_) | Self::EventFactory(_) | Self::Read => {
                PUBLIC | STATIC
            }
            Self::Constructor => crate::java::classfile::PROTECTED,
            Self::QName(method) => method.flags(),
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::OutputFactory(release) | Self::Factory(release) | Self::EventFactory(release) => {
                release
            }
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Delegate(d) => d.emit(class, linker, code)?,
            Self::Constructor => {}
            Self::NamedFactory(api) => return factory::named(class, api, linker, code),
            Self::OutputFactory(_) => {
                code.push(W::StructNewDefault(instance(XmlOutputFactoryImpl, linker)))
            }
            Self::Output(op) => return op.emit(class, linker, code),
            Self::EventFactory(_) => {
                code.push(W::StructNewDefault(instance(XmlEventFactoryImpl, linker)))
            }
            Self::Factory(_) => code.extend([
                W::I32Const(0),
                NO_REF,
                NO_REF,
                NO_REF,
                W::StructNew(instance(XmlInputFactoryImpl, linker)),
            ]),
            Self::FactoryProperty(property) => {
                property_method(class, property, false, linker, code)?
            }
            Self::SetCallback(slot) => code.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                streams::store(class, slot),
            ]),
            Self::Input(op) => return op.emit(class, linker, code),
            Self::ReaderProperty => property_method(class, Property::Get, true, linker, code)?,
            Self::Create(characters, source) => {
                return create(class, characters, source, linker, code);
            }
            Self::Read => return sax::read_stream_callback(class, SOURCE, linker, code),
            Self::Advance(operation) => return advance(class, operation, linker, code),
            Self::Close => {
                native_handle(class, code);
                code.push(W::Call(linker.import(Import::StaxClose)));
            }
            Self::Integer(selector, indexed) => {
                return Ok(integer(class, selector, indexed, linker, code));
            }
            Self::IsEvent(event) => {
                let locals = integer(class, abi::EVENT, false, linker, code);
                code.extend([W::I32Const(event), W::I32Eq]);
                return Ok(locals);
            }
            Self::TextStart => {
                let locals = integer(class, abi::TEXT_LENGTH, false, linker, code);
                code.extend([W::Drop, W::I32Const(0)]);
                return Ok(locals);
            }
            Self::Text(selector, args) => return text(class, selector, args, false, linker, code),
            Self::TextCharacters => {
                return text(class, abi::TEXT, Arguments::None, true, linker, code);
            }
            Self::CopyText => return copy_text(class, linker, code),
            Self::Require => {
                query_text(class, abi::REQUIRE, Arguments::Require, linker, code)?;
                code.extend([
                    W::Drop,
                    W::I32Const(abi::STREAM_ERROR),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                let message = W::Call(concat::word(
                    "The XML event does not match the requested type or name",
                    linker,
                ));
                let exception = error_fields(NO_REF, message, linker, code);
                code.extend([
                    NO_REF,
                    NO_REF,
                    W::StructNew(exception),
                    W::Throw(exceptions::TAG),
                    W::End,
                ]);
            }
            Self::LocatedError(cause) => {
                nonnull_with(2, Builtin::NullPointerException, linker, code);
                let number = crate::wasm::bytecode::instant::static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    linker,
                )?;
                code.push(W::LocalGet(0));
                for (prefix, accessor) in [
                    ("ParseError at [row,col]:[", "getLineNumber"),
                    (",", "getColumnNumber"),
                ] {
                    code.extend([
                        W::Call(concat::word(prefix, linker)),
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Builtin::Document(XmlLocation),
                            accessor,
                            "()I",
                            linker,
                        )?),
                        W::Call(number),
                    ]);
                }
                code.extend([
                    W::Call(concat::word("]\nMessage: ", linker)),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word("null", linker)),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                    W::Call(linker.concatenate_strings(6)),
                ]);
                let descriptor = if cause {
                    code.push(W::LocalGet(3));
                    "(Ljava/lang/String;Ljava/lang/Throwable;)V"
                } else {
                    "(Ljava/lang/String;)V"
                };
                code.extend([
                    W::Call(exception_constructor(
                        class,
                        Builtin::Exception,
                        descriptor,
                        linker,
                    )?),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 5,
                    },
                ]);
                if cause {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(3),
                        streams::store(class, 6),
                    ]);
                }
            }
            Self::NestedException => field(class, 6, 0, code),
            Self::Name(attribute) => return metadata::name(class, attribute, linker, code),
            Self::Location => {
                metadata::location(class, 1, linker, code);
                return Ok(vec![ValType::I32; 3]);
            }
            Self::Context => {
                native_handle(class, code);
                code.push(W::StructNew(instance(XmlNamespaceContextImpl, linker)));
            }
            Self::Prefixes => metadata::prefixes(class, linker, code)?,
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Null => code.push(NO_REF),
            Self::Events(op) => return op.emit(class, linker, code),
            Self::QName(method) => return method.emit(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn native_handle(class: u32, code: &mut Vec<W<'static>>) {
    field(class, HANDLE, 0, code);
    code.push(W::RefAsNonNull);
}

fn property_method<R: Read + Seek>(
    class: u32,
    property: Property,
    reader: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let equals = linker.string_equals();
    for (key, slot) in [
        (ALLOCATOR, 1),
        ("javax.xml.stream.reporter", 2),
        ("javax.xml.stream.resolver", 3),
    ] {
        code.extend([
            W::Call(concat::word(key, linker)),
            W::LocalGet(1),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        match property {
            Property::Supports => code.push(W::I32Const(1)),
            Property::Get => field(class, if reader { 4 + slot } else { slot }, 0, code),
            Property::Set => {
                nonnull_with(2, Builtin::IllegalArgumentException, linker, code);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    streams::store(class, slot),
                ]);
            }
        }
        code.extend([W::Return, W::End]);
    }
    for (name, namespace) in [(COALESCING, false), (NAMESPACE_AWARE, true)] {
        code.extend([
            W::Call(concat::word(name, linker)),
            W::LocalGet(1),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        match property {
            Property::Supports => code.push(W::I32Const(1)),
            Property::Get => {
                if namespace {
                    code.push(W::I32Const(1));
                } else if reader {
                    native_handle(class, code);
                    code.extend([
                        W::I32Const(abi::COALESCING),
                        W::I32Const(0),
                        W::Call(linker.import(Import::StaxInt)),
                    ]);
                } else {
                    field(class, 0, 0, code);
                }
                code.push(W::Call(linker.wrapper_factory(Primitive::Boolean)));
            }
            Property::Set => {
                let boolean = Builtin::Wrapper(Primitive::Boolean);
                let ty = linker.classes.load_builtin(boolean);
                code.extend([
                    W::LocalGet(2),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, code);
                code.push(W::End);
                if !namespace {
                    code.extend([W::LocalGet(0), cast(class)]);
                }
                code.extend([
                    W::LocalGet(2),
                    W::Call(virtual_call(boolean, "booleanValue", "()Z", linker)?),
                ]);
                if namespace {
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    throw(Builtin::IllegalArgumentException, linker, code);
                    code.push(W::End);
                } else {
                    code.push(W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    });
                }
            }
        }
        code.extend([W::Return, W::End]);
    }
    if matches!(property, Property::Supports) {
        code.push(W::I32Const(0));
    } else {
        throw(Builtin::IllegalArgumentException, linker, code);
    }
    Ok(())
}

fn copy_text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    nonnull(2, linker, code);
    native_handle(class, code);
    code.extend([
        W::LocalGet(2),
        cast(chars),
        W::LocalGet(1),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(linker.import(Import::StaxCopyText)),
        W::LocalSet(5),
    ]);
    check_status(5, linker, code);
    code.push(W::LocalGet(5));
    Ok(vec![ValType::I32])
}

fn create<R: Read + Seek>(
    factory: u32,
    characters: bool,
    info: SourceInfo,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let system_id = matches!(info, SourceInfo::SystemId);
    let source = if system_id { 2 } else { 1 };
    nonnull_with(source, Builtin::Document(XmlStreamError), linker, code);
    let local = if matches!(info, SourceInfo::Default) {
        2
    } else {
        3
    };
    let array = linker.classes.load(if characters { "[C" } else { "[B" })?;
    let mut flags = if characters { abi::CHARACTER_INPUT } else { 0 };
    // The Java 17 reference filters declarations shadowed by inner elements.
    if linker.classes.target_release() == 17 {
        flags |= abi::ACTIVE_PREFIXES_ONLY;
    }
    code.push(W::I32Const(flags));
    text_argument(
        matches!(info, SourceInfo::Encoding).then_some(2),
        linker,
        code,
    )?;
    field(factory, 0, 0, code);
    code.extend([
        W::Call(linker.import(Import::StaxOpen)),
        W::LocalGet(source),
        W::I32Const(4096),
        W::ArrayNewDefault(array),
        W::I32Const(0),
        if system_id { W::LocalGet(1) } else { NO_REF },
    ]);
    for slot in 1..=3 {
        field(factory, slot, 0, code);
    }
    code.extend([
        W::StructNew(instance(XmlStreamReaderImpl, linker)),
        W::LocalTee(local),
        W::Call(virtual_call(
            Builtin::Document(XmlStreamReader),
            "next",
            "()I",
            linker,
        )?),
        W::Drop,
        W::LocalGet(local),
    ]);
    Ok(vec![PAYLOAD])
}

fn advance<R: Read + Seek>(
    class: u32,
    operation: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STATUS: u32 = 1;
    const CAUSE: u32 = 2;
    const VALUE: u32 = 3;
    const LOCATION: u32 = 4;
    native_handle(class, code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::RefFunc(linker.call(
            class,
            &MethodRef {
                class: XmlStreamReaderImpl.name().into(),
                name: "readInput".into(),
                descriptor: READ_CALLBACK.into(),
            },
            false,
        )?),
    ]);
    field(class, SCRATCH, 0, code);
    code.extend([
        W::RefCastNonNull(ARRAY_HEAP),
        W::I32Const(operation),
        W::Call(linker.import(Import::StaxAdvance)),
        W::LocalSet(CAUSE),
        W::LocalTee(STATUS),
        W::I32Const(abi::NO_MORE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NoSuchElementException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(STATUS),
        W::I32Const(abi::STREAM_ERROR),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    query_text(class, abi::RESULT_TEXT, Arguments::None, linker, code)?;
    code.extend([W::LocalSet(VALUE), W::Drop]);
    string_value(VALUE, linker, code);
    code.push(W::LocalSet(VALUE));
    let exception = error_fields(W::LocalGet(CAUSE), W::LocalGet(VALUE), linker, code);
    code.extend([
        W::LocalGet(CAUSE),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    metadata::location(class, LOCATION, linker, code);
    code.extend([
        W::Else,
        NO_REF,
        W::End,
        W::LocalGet(CAUSE),
        W::StructNew(exception),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if operation == abi::ELEMENT_TEXT {
        query_text(class, abi::RESULT_TEXT, Arguments::None, linker, code)?;
        code.extend([W::LocalSet(VALUE), W::Drop]);
        string_value(VALUE, linker, code);
    } else {
        code.push(W::LocalGet(STATUS));
    }
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn error_fields<R: Read + Seek>(
    cause: W<'static>,
    message: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> u32 {
    let exception = linker.exception(Builtin::Document(XmlStreamError));
    code.extend(
        exceptions::new_throwable(exception, cause, message, true)
            .into_iter()
            .take(exceptions::THROWABLE_FIELDS.len()),
    );
    exception
}

fn integer<R: Read + Seek>(
    class: u32,
    selector: i32,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let status = if indexed { 2 } else { 1 };
    native_handle(class, code);
    code.extend([
        W::I32Const(selector),
        if indexed {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        W::Call(linker.import(Import::StaxInt)),
        W::LocalSet(status),
    ]);
    check_status(status, linker, code);
    code.push(W::LocalGet(status));
    vec![ValType::I32]
}

fn text<R: Read + Seek>(
    class: u32,
    selector: i32,
    args: Arguments,
    array: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let status = match args {
        Arguments::None => 1,
        Arguments::Index | Arguments::Prefix => 2,
        Arguments::Attribute => 3,
        Arguments::Require => 4,
    };
    let chars = status + 1;
    query_text(class, selector, args, linker, code)?;
    code.extend([W::LocalSet(chars), W::LocalSet(status)]);
    check_status(status, linker, code);
    if array {
        code.push(W::LocalGet(chars));
    } else {
        string_value(chars, linker, code);
    }
    Ok(vec![ValType::I32, PAYLOAD])
}

fn query_text<R: Read + Seek>(
    class: u32,
    selector: i32,
    args: Arguments,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if matches!(args, Arguments::Prefix) {
        nonnull_with(1, Builtin::IllegalArgumentException, linker, code);
    }
    native_handle(class, code);
    code.extend([
        W::I32Const(selector),
        if matches!(args, Arguments::Index | Arguments::Require) {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
    ]);
    text_argument(
        match args {
            Arguments::Prefix | Arguments::Attribute => Some(1),
            Arguments::Require => Some(2),
            _ => None,
        },
        linker,
        code,
    )?;
    text_argument(
        match args {
            Arguments::Attribute => Some(2),
            Arguments::Require => Some(3),
            _ => None,
        },
        linker,
        code,
    )?;
    code.extend([
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[C")?,
            array_size: 0,
        },
        W::Call(linker.import(Import::StaxText)),
    ]);
    Ok(())
}

fn text_argument<R: Read + Seek>(
    local: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let Some(local) = local else {
        code.push(W::RefNull(ARRAY_HEAP));
        return Ok(());
    };
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: true,
            heap_type: ARRAY_HEAP,
        }))),
        W::RefNull(ARRAY_HEAP),
        W::Else,
    ]);
    code.extend(standard::text(
        local,
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    code.push(W::End);
    Ok(())
}

fn string_value<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        NO_REF,
        W::Else,
        W::LocalGet(local),
        W::StructNew(linker.runtime_string()),
        W::End,
    ]);
}

fn check_status<R: Read + Seek>(status: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(status),
        W::I32Const(abi::BAD_INDEX),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(status),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);
}

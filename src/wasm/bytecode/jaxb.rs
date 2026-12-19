//! Jakarta XML Binding runtime. Old javax.xml.bind names use the archive
//! remapper; javax.xml.namespace and JAXP types keep their Java SE names.
use super::{
    Body,
    documents::{cast, field, nonnull_with, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{
    ABSTRACT, BRIDGE, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC, SYNTHETIC,
};
use Builtin::Jaxb as J;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

mod adaptation;
mod adapters;
mod attachment;
mod binder;
mod binding;
mod convenience;
mod converter;
mod dom;
mod errors;
mod events;
mod factory;
mod handlers;
mod helper_reader;
mod helper_writer;
mod location;
mod members;
mod read;
mod schema;
pub(super) mod signatures;
mod util;
mod write;

macro_rules! types {
    ($($class:ident => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub(super) enum Class { $($class),+ }
        impl Class {
            pub(super) const ALL:&[Self]=&[$(Self::$class),+];
            pub(super) fn name(self)->&'static str {
                #[allow(unreachable_patterns)]
                match self {
                    Self::JaxbSourceReader => "javawc/internal/JaxbSourceReader",
                    Self::JaxbResultHandler => "javawc/internal/JaxbResultHandler",
                    Self::DataHandler => "jakarta/activation/DataHandler",
                    Self::BinderImpl => "javawc/internal/JAXBBinder",
                    Self::ContextImpl => "javawc/internal/JAXBContext",
                    Self::WriterImpl => "javawc/internal/JAXBMarshaller",
                    Self::ReaderImpl => "javawc/internal/JAXBUnmarshaller",
                    Self::IntrospectorImpl => "javawc/internal/JAXBIntrospector",
                    $(Self::$class => concat!("jakarta/xml/bind/",$name)),+
                }
            }
        }
    }
}

types! {
    Binder=>"Binder", BinderImpl=>"BinderImpl", JAXBContextFactory=>"JAXBContextFactory",
    JaxbFacade=>"JAXB", JAXBContext=>"JAXBContext", Marshaller=>"Marshaller",Unmarshaller=>"Unmarshaller",
    ContextImpl=>"ContextImpl", WriterImpl=>"WriterImpl", ReaderImpl=>"ReaderImpl",IntrospectorImpl=>"IntrospectorImpl",
    AttachmentMarshaller=>"attachment/AttachmentMarshaller", AttachmentUnmarshaller=>"attachment/AttachmentUnmarshaller",
    DataHandler=>"DataHandler",
    AbstractMarshallerImpl=>"helpers/AbstractMarshallerImpl",
    AbstractUnmarshallerImpl=>"helpers/AbstractUnmarshallerImpl",
    DefaultValidationEventHandler=>"helpers/DefaultValidationEventHandler",
    MarshallerListener=>"Marshaller$Listener", UnmarshallerListener=>"Unmarshaller$Listener",
    UnmarshallerHandler=>"UnmarshallerHandler",
    JAXBSource=>"util/JAXBSource", JAXBResult=>"util/JAXBResult",
    JaxbSourceReader=>"JaxbSourceReader", JaxbResultHandler=>"JaxbResultHandler",
    ValidationEventCollector=>"util/ValidationEventCollector",
    ValidationEventImpl=>"helpers/ValidationEventImpl",ValidationEventLocatorImpl=>"helpers/ValidationEventLocatorImpl",
    NotIdentifiableEventImpl=>"helpers/NotIdentifiableEventImpl", ParseConversionEventImpl=>"helpers/ParseConversionEventImpl",
    PrintConversionEventImpl=>"helpers/PrintConversionEventImpl",DatatypeConverterInterface=>"DatatypeConverterInterface",
    JAXBElement=>"JAXBElement", GlobalScope=>"JAXBElement$GlobalScope",
    JAXBPermission=>"JAXBPermission", JAXBIntrospector=>"JAXBIntrospector",
    Element=>"Element", SchemaOutputResolver=>"SchemaOutputResolver",
    JAXBException=>"JAXBException", PropertyException=>"PropertyException",
    MarshalException=>"MarshalException", UnmarshalException=>"UnmarshalException",
    ValidationException=>"ValidationException", DataBindingException=>"DataBindingException",
    TypeConstraintException=>"TypeConstraintException",
    ValidationEvent=>"ValidationEvent", ValidationEventHandler=>"ValidationEventHandler",
    ValidationEventLocator=>"ValidationEventLocator",
    ParseConversionEvent=>"ParseConversionEvent",PrintConversionEvent=>"PrintConversionEvent",
    NotIdentifiableEvent=>"NotIdentifiableEvent",
    DatatypeConverter=>"DatatypeConverter",
    XmlAdapter=>"annotation/adapters/XmlAdapter",
    CollapsedStringAdapter=>"annotation/adapters/CollapsedStringAdapter",
    HexBinaryAdapter=>"annotation/adapters/HexBinaryAdapter",
    NormalizedStringAdapter=>"annotation/adapters/NormalizedStringAdapter",
    DomHandler=>"annotation/DomHandler",W3CDomHandler=>"annotation/W3CDomHandler",
    ElementDefault=>"annotation/XmlElement$DEFAULT",ElementGlobal=>"annotation/XmlElementDecl$GLOBAL",
    RefDefault=>"annotation/XmlElementRef$DEFAULT", SchemaDefault=>"annotation/XmlSchemaType$DEFAULT",
    TypeDefault=>"annotation/XmlType$DEFAULT", AdapterDefault=>"annotation/adapters/XmlJavaTypeAdapter$DEFAULT",
}

pub(super) const ELEMENT_FIELDS: &[(u16, &str, &str)] = &[
    (PROTECTED | FINAL, "name", "Ljavax/xml/namespace/QName;"),
    (PROTECTED | FINAL, "declaredType", "Ljava/lang/Class;"),
    (PROTECTED | FINAL, "scope", "Ljava/lang/Class;"),
    (PROTECTED, "value", "Ljava/lang/Object;"),
    (PROTECTED, "nil", "Z"),
];

impl Class {
    pub(super) fn access(self) -> u16 {
        if matches!(
            self,
            ContextImpl
                | BinderImpl
                | WriterImpl
                | ReaderImpl
                | IntrospectorImpl
                | JaxbSourceReader
                | JaxbResultHandler
        ) {
            return PUBLIC | FINAL;
        }
        PUBLIC
            | match self {
                Marshaller
                | JAXBContextFactory
                | Unmarshaller
                | DatatypeConverterInterface
                | Element
                | DomHandler
                | ValidationEvent
                | UnmarshallerHandler
                | ValidationEventHandler
                | ValidationEventLocator
                | ParseConversionEvent
                | PrintConversionEvent
                | NotIdentifiableEvent => ABSTRACT | INTERFACE,
                JAXBContext
                | Binder
                | AbstractMarshallerImpl
                | AbstractUnmarshallerImpl
                | MarshallerListener
                | UnmarshallerListener
                | XmlAdapter
                | JAXBIntrospector
                | SchemaOutputResolver
                | AttachmentMarshaller
                | AttachmentUnmarshaller => ABSTRACT,
                JaxbFacade
                | JAXBPermission
                | GlobalScope
                | DatatypeConverter
                | HexBinaryAdapter
                | NormalizedStringAdapter
                | ElementDefault
                | ElementGlobal
                | RefDefault
                | SchemaDefault
                | TypeDefault
                | AdapterDefault => FINAL,
                _ => 0,
            }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            JAXBElement => &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            JAXBException | TypeConstraintException => &[PAYLOAD; 2],
            W3CDomHandler | ValidationEventCollector | ContextImpl | IntrospectorImpl => &[PAYLOAD],
            DataHandler => &[PAYLOAD; 2],
            AbstractMarshallerImpl => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
            ],
            AbstractUnmarshallerImpl | JaxbSourceReader => &[PAYLOAD; 2],
            JaxbResultHandler => &[PAYLOAD; 4],
            JAXBResult => &[PAYLOAD],
            BinderImpl | ReaderImpl => &[PAYLOAD; 5],
            WriterImpl => &[
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ],
            ValidationEventImpl => &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD],
            ValidationEventLocatorImpl => &[
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
            ],
            _ => &[],
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            JAXBSource => Builtin::Document(super::documents::Class::SaxSource),
            JAXBResult => Builtin::Document(super::documents::Class::SaxResult),
            JaxbSourceReader => Builtin::Document(super::documents::Class::SaxFilterImpl),
            JaxbResultHandler => Builtin::Document(super::documents::Class::SaxDefaultHandler),
            BinderImpl => J(Binder),
            ContextImpl => J(JAXBContext),
            IntrospectorImpl => J(JAXBIntrospector),
            ParseConversionEventImpl | PrintConversionEventImpl | NotIdentifiableEventImpl => {
                J(ValidationEventImpl)
            }
            JAXBException => Builtin::Exception,
            DataBindingException | TypeConstraintException => Builtin::RuntimeException,
            PropertyException | MarshalException | UnmarshalException | ValidationException => {
                J(JAXBException)
            }
            JAXBPermission => {
                Builtin::SecurityDomain(super::security_domain::Class::BasicPermission)
            }
            CollapsedStringAdapter | HexBinaryAdapter | NormalizedStringAdapter => J(XmlAdapter),
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            JaxbResultHandler => vec![J(UnmarshallerHandler)],
            UnmarshallerHandler => vec![Builtin::Document(
                super::documents::Class::SaxContentHandler,
            )],
            WriterImpl | AbstractMarshallerImpl => vec![J(Marshaller)],
            ReaderImpl | AbstractUnmarshallerImpl => vec![J(Unmarshaller)],
            DefaultValidationEventHandler | ValidationEventCollector => {
                vec![J(ValidationEventHandler)]
            }
            ValidationEventImpl => vec![J(ValidationEvent)],
            ValidationEventLocatorImpl => vec![J(ValidationEventLocator)],
            NotIdentifiableEventImpl => vec![J(NotIdentifiableEvent)],
            ParseConversionEventImpl => vec![J(ParseConversionEvent)],
            PrintConversionEventImpl => vec![J(PrintConversionEvent)],
            JAXBElement => vec![Builtin::Serializable],
            W3CDomHandler => vec![J(DomHandler)],
            ParseConversionEvent | PrintConversionEvent | NotIdentifiableEvent => {
                vec![J(ValidationEvent)]
            }
            _ => vec![],
        }
    }
}
#[derive(Clone, Copy)]
enum Op {
    Noop,
    HelperReader,
    HelperWriter,
    Util,
    Binder,
    Factory,
    Schema,
    Handler,
    Attachment,
    Abstract,
    Facade,
    Location,
    Converter,
    Event,
    Binding,
    Write,
    Read,
    Adapter,
    Dom,
    Error,
    Get(u32),
    Set(u32),
    Element,
    Permission,
}
pub(super) struct Method {
    op: Op,
    access: u16,
}
const OBJ: &str = "()Ljava/lang/Object;";
const STRING: &str = "()Ljava/lang/String;";
const VALUE: &str = "(Ljava/lang/Object;)V";
const TYPE: &str = "()Ljava/lang/Class;";
const LONG: &str =
    "(Ljavax/xml/namespace/QName;Ljava/lang/Class;Ljava/lang/Class;Ljava/lang/Object;)V";
const SHORT: &str = "(Ljavax/xml/namespace/QName;Ljava/lang/Class;Ljava/lang/Object;)V";

runtime_methods! {
    [fn] class,name,descriptor=>Op;
    (JAXBElement,"<init>",SHORT|LONG)=>Op::Element,
    (JAXBElement,"getName","()Ljavax/xml/namespace/QName;")=>Op::Get(0),
    (JAXBElement,"getDeclaredType",TYPE)=>Op::Get(1),
    (JAXBElement,"getScope",TYPE)=>Op::Get(2),
    (JAXBElement,"getValue",OBJ)=>Op::Get(3),
    (JAXBElement,"setValue",VALUE)=>Op::Set(3),
    (JAXBElement,"setNil","(Z)V")=>Op::Set(4),
    (JAXBElement,"isNil"|"isGlobalScope"|"isTypeSubstituted","()Z")=>Op::Element,
    (JAXBPermission,"<init>","(Ljava/lang/String;)V")=>Op::Permission,
    (JAXBContext|ContextImpl,"generateSchema","(Ljakarta/xml/bind/SchemaOutputResolver;)V")=>Op::Schema,
    (JAXBIntrospector|SchemaOutputResolver,"<init>","()V")=>Op::Noop,
    (JAXBIntrospector,"isElement","(Ljava/lang/Object;)Z")=>Op::Abstract,
    (JAXBIntrospector,"getElementName","(Ljava/lang/Object;)Ljavax/xml/namespace/QName;")=>Op::Abstract,
    (JAXBIntrospector,"getValue","(Ljava/lang/Object;)Ljava/lang/Object;")=>Op::Element,
    (SchemaOutputResolver,"createOutput","(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/transform/Result;")=>Op::Abstract,
    (ValidationEventHandler,"handleEvent","(Ljakarta/xml/bind/ValidationEvent;)Z")=>Op::Abstract,
    (ValidationEvent,"getSeverity","()I")=>Op::Abstract,
    (ValidationEvent,"getMessage",STRING)=>Op::Abstract,
    (ValidationEvent,"getLinkedException","()Ljava/lang/Throwable;")=>Op::Abstract,
    (ValidationEvent,"getLocator","()Ljakarta/xml/bind/ValidationEventLocator;")=>Op::Abstract,
    (ValidationEventLocator,"getURL","()Ljava/net/URL;")=>Op::Abstract,
    (ValidationEventLocator,"getOffset"|"getLineNumber"|"getColumnNumber","()I")=>Op::Abstract,
    (ValidationEventLocator,"getObject",OBJ)=>Op::Abstract,
    (ValidationEventLocator,"getNode","()Lorg/w3c/dom/Node;")=>Op::Abstract,
}

impl Method {
    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        operation_signatures(class)
            .chain(convenience::operation_signatures(class))
            .chain(location::operation_signatures(class))
            .chain(errors::operation_signatures(class))
            .chain(converter::operation_signatures(class))
            .chain(helper_reader::operation_signatures(class))
            .chain(helper_writer::operation_signatures(class))
            .chain(binder::operation_signatures(class))
            .chain(factory::operation_signatures(class))
            .chain(util::operation_signatures(class))
            .chain(handlers::operation_signatures(class))
            .chain(events::operation_signatures(class))
            .chain(binding::operation_signatures(class))
            .chain(write::operation_signatures(class))
            .chain(read::operation_signatures(class))
            .chain(attachment::operation_signatures(class))
            .chain(adapters::operation_signatures(class))
            .chain(dom::operation_signatures(class))
    }
    pub(super) fn find(class: Class, name: &str, desc: &str) -> Option<Self> {
        let op = operation(class, name, desc)
            .or_else(|| convenience::operation(class, name, desc))
            .or_else(|| location::operation(class, name, desc))
            .or_else(|| errors::operation(class, name, desc))
            .or_else(|| converter::operation(class, name, desc))
            .or_else(|| helper_reader::operation(class, name, desc))
            .or_else(|| helper_writer::operation(class, name, desc))
            .or_else(|| binder::operation(class, name, desc))
            .or_else(|| factory::operation(class, name, desc))
            .or_else(|| util::operation(class, name, desc))
            .or_else(|| handlers::operation(class, name, desc))
            .or_else(|| events::operation(class, name, desc))
            .or_else(|| binding::operation(class, name, desc))
            .or_else(|| write::operation(class, name, desc))
            .or_else(|| read::operation(class, name, desc))
            .or_else(|| attachment::operation(class, name, desc))
            .or_else(|| adapters::operation(class, name, desc))
            .or_else(|| dom::operation(class, name, desc))?;
        let access = match (class, name) {
            (AbstractMarshallerImpl, _) => helper_writer::flags(name, desc),
            (AbstractUnmarshallerImpl, _) => helper_reader::flags(name, desc),
            (Binder | MarshallerListener | UnmarshallerListener, "<init>") => PROTECTED,
            (JAXBContext, "newInstance") => {
                PUBLIC
                    | STATIC
                    | if !desc.starts_with("([") || desc.contains("Map;") {
                        0
                    } else {
                        crate::java::classfile::VARARGS
                    }
            }
            (
                JAXBContext
                | JAXBIntrospector
                | XmlAdapter
                | SchemaOutputResolver
                | AttachmentMarshaller
                | AttachmentUnmarshaller,
                "<init>",
            ) => PROTECTED,
            (JaxbFacade | DatatypeConverter, _) | (JAXBIntrospector, "getValue") => PUBLIC | STATIC,
            (
                NormalizedStringAdapter | CollapsedStringAdapter,
                "isWhiteSpace" | "isWhiteSpaceExceptSpace",
            ) => PROTECTED | STATIC,
            (HexBinaryAdapter | NormalizedStringAdapter | CollapsedStringAdapter, _)
                if desc == "(Ljava/lang/Object;)Ljava/lang/Object;" =>
            {
                PUBLIC | SYNTHETIC | BRIDGE
            }
            (W3CDomHandler, _)
                if desc.contains("Ljavax/xml/transform/Result;")
                    || desc.starts_with("(Ljava/lang/Object;") =>
            {
                PUBLIC | SYNTHETIC | BRIDGE
            }
            _ if matches!(op, Op::Abstract) => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        };
        Some(Self { op, access })
    }
    pub(super) fn access(&self) -> u16 {
        self.access
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        m: &MethodRef,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let mut locals = vec![];
        match self.op {
            Op::Abstract => c.push(W::Unreachable),
            Op::Noop => (),
            Op::Attachment => locals = attachment::emit(class, m, l, c)?,
            Op::Location => locals = location::emit(class, m, l, c)?,
            Op::Facade => locals = convenience::emit(class, m, l, c)?,
            Op::Converter => locals = converter::emit(class, m, l, c)?,
            Op::HelperReader => locals = helper_reader::emit(class, m, l, c)?,
            Op::HelperWriter => locals = helper_writer::emit(class, m, l, c)?,
            Op::Binder => locals = binder::emit(class, m, l, c)?,
            Op::Factory => locals = factory::emit(class, m, l, c)?,
            Op::Schema => locals = schema::emit(class, l, c)?,
            Op::Util => locals = util::emit(class, m, l, c)?,
            Op::Handler => locals = handlers::emit(class, m, l, c)?,
            Op::Event => locals = events::emit(class, m, l, c)?,
            Op::Binding => locals = binding::emit(class, m, l, c)?,
            Op::Write => locals = write::emit(class, m, l, c)?,
            Op::Read => locals = read::emit(class, m, l, c)?,
            Op::Adapter => locals = adapters::emit(class, m, l, c)?,
            Op::Dom => locals = dom::emit(class, m, l, c)?,
            Op::Error => locals = errors::emit(class, m, l, c)?,
            Op::Get(i) => field(class, i, 0, c),
            Op::Set(i) => c.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, i)]),
            Op::Element => element(class, m, l, c)?,
            Op::Permission => {
                let (_, init) = super::collections::constructor(
                    class,
                    JAXBPermission.parent(),
                    &m.descriptor,
                    l,
                )?;
                c.extend([W::LocalGet(0), W::LocalGet(1), W::Call(init)]);
            }
        }
        c.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn set(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn element<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let scope = l.classes.load_builtin(J(GlobalScope));
    let global = l.class_mirror(scope).1;
    match m.name.as_str() {
        "<init>" => {
            nonnull_with(2, Builtin::IllegalArgumentException, l, c);
            nonnull_with(1, Builtin::IllegalArgumentException, l, c);
            let long = m.descriptor == LONG;
            for i in 0..2 {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(i + 1),
                    set(class, i),
                ]);
            }
            c.extend([W::LocalGet(0), cast(class)]);
            if long {
                c.extend([
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(global),
                    W::Else,
                    W::LocalGet(3),
                    W::End,
                ]);
            } else {
                c.push(W::Call(global));
            }
            c.extend([
                set(class, 2),
                W::LocalGet(0),
                W::LocalGet(if long { 4 } else { 3 }),
                W::Call(virtual_call(J(JAXBElement), "setValue", VALUE, l)?),
            ]);
        }
        "isNil" => {
            field(class, 3, 0, c);
            c.push(W::RefIsNull);
            field(class, 4, 0, c);
            c.push(W::I32Or);
        }
        "isGlobalScope" => {
            field(class, 2, 0, c);
            c.extend([W::Call(global), W::RefEq]);
        }
        "isTypeSubstituted" => {
            field(class, 3, 0, c);
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(class, 3, 0, c);
            c.push(W::Call(virtual_call(Builtin::Object, "getClass", TYPE, l)?));
            field(class, 1, 0, c);
            c.extend([W::RefEq, W::I32Eqz]);
        }
        "getValue" => {
            c.push(W::LocalGet(0));
            let id = l.classes.load_builtin(J(JAXBElement));
            l.type_test(id, c);
            c.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(0),
                W::Call(virtual_call(J(JAXBElement), "getValue", OBJ, l)?),
                W::Else,
                W::LocalGet(0),
                W::End,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(())
}

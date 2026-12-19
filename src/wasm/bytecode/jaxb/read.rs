//! Bind a single StAX subtree directly to archive classes. Reader and
//! InputStream entry points share the deployment's fastxml-backed factory.
use super::{
    Class,
    Class::*,
    Op, adaptation,
    binding::{self, Kind, Model, Property, Wire},
};
use crate::{
    java::classfile::{ABSTRACT, INTERFACE, MethodRef},
    wasm::bytecode::{
        boxing::Primitive,
        collections::{self, Class as C},
        concat::word,
        documents::{Class as D, cast, nonnull_with, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        filesystem::path::Cleanup,
        instant::static_call,
        link::Linker,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const SAX_INPUT: &str = "(Lorg/xml/sax/InputSource;)Ljava/lang/Object;";
const CHAR_READER: &str = "(Ljava/io/Reader;)Ljavax/xml/stream/XMLStreamReader;";
const BYTE_READER: &str = "(Ljava/io/InputStream;)Ljavax/xml/stream/XMLStreamReader;";
const ENCODED_READER: &str =
    "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/xml/stream/XMLStreamReader;";
const SOURCE: &str = "(Ljavax/xml/transform/Source;)Ljava/lang/Object;";
const TYPED_SOURCE: &str =
    "(Ljavax/xml/transform/Source;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;";
const INPUT: &str = "(Ljava/io/InputStream;)Ljava/lang/Object;";
const READER: &str = "(Ljava/io/Reader;)Ljava/lang/Object;";
const STAX: &str = "(Ljavax/xml/stream/XMLStreamReader;)Ljava/lang/Object;";
const CHILD: &str =
    "(Ljavax/xml/stream/XMLStreamReader;Ljava/lang/Class;Ljava/lang/Object;)Ljava/lang/Object;";
const TYPED: &str =
    "(Ljavax/xml/stream/XMLStreamReader;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;";
const XML: Builtin = Builtin::Document(D::XmlStreamReader);
const FACTORY: Builtin = Builtin::Document(D::XmlInputFactory);
const STRING: &str = "()Ljava/lang/String;";
const EMPTY: BlockType = BlockType::Empty;
const CUR: u32 = 1;
const DECLARED: u32 = 2;
const BEAN: u32 = 3;
const NAME: u32 = 4;
const NS: u32 = 5;
const TEXT: u32 = 6;
const TMP: u32 = 7;
const RESULT: u32 = 8;
const EVENT: u32 = 9;
const DEPTH: u32 = 10;
const PARENT: u32 = DEPTH + 1;
const LISTS: u32 = PARENT + 1;
const COLLECTION: Builtin = Builtin::Collections(C::Collection);
use crate::wasm::bytecode::Code;

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (Unmarshaller|ReaderImpl,"getAttachmentUnmarshaller","()Ljakarta/xml/bind/attachment/AttachmentUnmarshaller;")=>if class==Unmarshaller{Op::Abstract}else{Op::Read},
    (Unmarshaller|ReaderImpl,"setAttachmentUnmarshaller","(Ljakarta/xml/bind/attachment/AttachmentUnmarshaller;)V")=>if class==Unmarshaller{Op::Abstract}else{Op::Read},
    (Unmarshaller,"unmarshal",INPUT|READER|STAX|TYPED|SOURCE|TYPED_SOURCE|SAX_INPUT)=>Op::Abstract,
    (ReaderImpl,"readChild",CHILD)=>Op::Read,
    (ReaderImpl,"unmarshal",INPUT|READER|STAX|TYPED|SOURCE|TYPED_SOURCE|SAX_INPUT)=>Op::Read,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match method.name.as_str() {
        "getAttachmentUnmarshaller" => {
            super::field(class, 2, 0, c);
            return Ok(vec![]);
        }
        "setAttachmentUnmarshaller" => {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                super::set(class, 2),
            ]);
            return Ok(vec![]);
        }
        _ => {}
    }
    let desc = method.descriptor.as_str();
    let typed = matches!(desc, TYPED | TYPED_SOURCE);
    let mut list_count = 0;
    // A child consumes its end tag but leaves advancement to the parent loop.
    if desc == CHILD {
        // The third argument shares the slot later occupied by the new bean.
        c.extend([W::LocalGet(BEAN), W::LocalSet(PARENT)]);
        let models = binding::models(l)?;
        resolve_type(class, &models, l, c)?;
        for model in models {
            list_count =
                list_count.max(model.fields.iter().filter(|p| p.repeated.is_some()).count());
            c.extend([
                W::LocalGet(DECLARED),
                W::Call(l.class_mirror(model.id).1),
                W::RefEq,
                W::If(EMPTY),
            ]);
            bind(class, &model, l, c)?;
            c.push(W::End);
        }
        failure(class, "Unknown nested JAXB type", l, c)?;
        let mut locals = vec![PAYLOAD; 5];
        locals.extend([ValType::I32; 2]);
        locals.extend(vec![PAYLOAD; 1 + list_count]);
        return Ok(locals);
    }
    nonnull_with(CUR, Builtin::IllegalArgumentException, l, c);
    if typed {
        nonnull_with(DECLARED, Builtin::IllegalArgumentException, l, c);
    }
    if matches!(desc, STAX | TYPED) {
        // JAXB requires callers to position their cursor on START_DOCUMENT
        // or START_ELEMENT and leaves a supplied cursor open.
        c.extend([
            W::LocalGet(CUR),
            W::Call(virtual_call(XML, "getEventType", "()I", l)?),
            W::LocalTee(EVENT),
            W::I32Const(7),
            W::I32Ne,
            W::LocalGet(EVENT),
            W::I32Const(1),
            W::I32Ne,
            W::I32And,
            W::If(EMPTY),
        ]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::IllegalStateException),
        ));
        c.push(W::End);
    }
    if matches!(desc, SOURCE | TYPED_SOURCE) {
        // The reference Source overload rejects StAXSource without
        // advancing its cursor. XMLStreamReader has a separate overload.
        let stax = l.classes.load_builtin(Builtin::Document(D::StaxSource));
        c.push(W::LocalGet(CUR));
        l.type_test(stax, c);
        c.push(W::If(EMPTY));
        c.extend(exceptions::throw_new(
            l.exception(Builtin::IllegalArgumentException),
        ));
        c.push(W::End);
    }
    exceptions::open_catch(c);
    if matches!(desc, SOURCE | TYPED_SOURCE | SAX_INPUT) {
        from_source(class, desc, typed, l, c)?;
    } else if matches!(desc, INPUT | READER) {
        from_stream(
            class,
            CUR,
            if desc == INPUT {
                BYTE_READER
            } else {
                CHAR_READER
            },
            false,
            l,
            c,
        )?;
        c.push(W::Return);
    } else {
        c.extend([
            W::LocalGet(EVENT),
            W::I32Const(7),
            W::I32Eq,
            W::If(EMPTY),
            W::LocalGet(CUR),
            W::Call(virtual_call(XML, "nextTag", "()I", l)?),
            W::Drop,
            W::End,
        ]);
        if typed {
            c.extend([
                W::LocalGet(CUR),
                W::Call(virtual_call(
                    XML,
                    "getName",
                    "()Ljavax/xml/namespace/QName;",
                    l,
                )?),
                W::LocalSet(NAME),
            ]);
        } else {
            read_name(l, c)?;
        }
        if typed {
            let string = l.classes.load_builtin(Builtin::String);
            c.extend([
                W::LocalGet(DECLARED),
                W::Call(l.class_mirror(string).1),
                W::RefEq,
                W::If(EMPTY),
            ]);
            root(class, string, true, l, c)?;
            c.push(W::End);
        }
        for model in binding::models(l)? {
            list_count =
                list_count.max(model.fields.iter().filter(|p| p.repeated.is_some()).count());
            if typed {
                c.extend([
                    W::LocalGet(DECLARED),
                    W::Call(l.class_mirror(model.id).1),
                    W::RefEq,
                ]);
            } else {
                if !model.root {
                    continue;
                }
                matches_name(&model.name, &model.namespace, l, c)?;
            }
            c.push(W::If(EMPTY));
            binding::allowed(class, &model, l, c)?;
            c.push(W::If(EMPTY));
            root(class, model.id, typed, l, c)?;
            c.extend([W::End, W::End]);
        }
        failure(class, "Unexpected XML root or unregistered class", l, c)?;
    }
    exceptions::close_catch(c);
    c.push(W::LocalSet(TEXT));
    for ty in [Builtin::Jaxb(JAXBException), Builtin::Error] {
        c.push(W::LocalGet(TEXT));
        let id = l.classes.load_builtin(ty);
        l.type_test(id, c);
        c.extend([
            W::If(EMPTY),
            W::LocalGet(TEXT),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    let (ty, init) = collections::constructor(
        class,
        Builtin::Jaxb(UnmarshalException),
        "(Ljava/lang/String;Ljava/lang/Throwable;)V",
        l,
    )?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(TMP),
        W::Call(word("Unable to unmarshal XML", l)),
        W::LocalGet(TEXT),
        W::Call(init),
        W::LocalGet(TMP),
        W::Throw(exceptions::TAG),
    ]);
    let mut locals = vec![PAYLOAD; if typed { 6 } else { 7 }];
    locals.extend([ValType::I32; 2]);
    locals.extend(vec![PAYLOAD; 1 + list_count]);
    Ok(locals)
}

// Convert stream-backed JAXP sources once, then use SAX's character,
// byte and system ID precedence. Never open a system ID just for metadata.
fn from_source<R: Read + Seek>(
    class: u32,
    desc: &str,
    typed: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let input = Builtin::Document(D::InputSource);
    if desc != SAX_INPUT {
        let sax = Builtin::Document(D::SaxSource);
        let id = l.classes.load_builtin(sax);
        c.push(W::LocalGet(CUR));
        l.type_test(id, c);
        c.extend([
            W::If(EMPTY),
            W::LocalGet(CUR),
            W::Call(virtual_call(
                sax,
                "getXMLReader",
                "()Lorg/xml/sax/XMLReader;",
                l,
            )?),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
        ]);
        failure(class, "Custom SAX readers are not supported", l, c)?;
        c.extend([
            W::End,
            W::End,
            W::LocalGet(CUR),
            W::Call(static_call(
                class,
                sax,
                "sourceToInputSource",
                "(Ljavax/xml/transform/Source;)Lorg/xml/sax/InputSource;",
                l,
            )?),
            W::LocalTee(CUR),
            W::RefIsNull,
            W::If(EMPTY),
        ]);
        failure(class, "Missing XML input source", l, c)?;
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(CUR),
        W::Call(virtual_call(
            input,
            "getCharacterStream",
            "()Ljava/io/Reader;",
            l,
        )?),
        W::LocalTee(TMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    from_stream(class, TMP, CHAR_READER, typed, l, c)?;
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(CUR),
        W::Call(virtual_call(input, "getEncoding", STRING, l)?),
        W::LocalSet(NS),
        W::LocalGet(CUR),
        W::Call(virtual_call(
            input,
            "getByteStream",
            "()Ljava/io/InputStream;",
            l,
        )?),
        W::LocalTee(TMP),
        W::RefIsNull,
        W::If(EMPTY),
        W::LocalGet(CUR),
        W::Call(virtual_call(input, "getSystemId", STRING, l)?),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    failure(class, "Missing XML system ID", l, c)?;
    c.extend([
        W::End,
        W::LocalGet(NAME),
        W::I32Const(58),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::I32Const(0),
        W::I32GtS,
        W::If(EMPTY),
    ]);
    let (url, init) = collections::constructor(class, Builtin::Url, "(Ljava/lang/String;)V", l)?;
    c.extend([
        W::StructNewDefault(url),
        W::LocalTee(TMP),
        W::LocalGet(NAME),
        W::Call(init),
        W::LocalGet(TMP),
        W::Call(virtual_call(
            Builtin::Url,
            "openStream",
            "()Ljava/io/InputStream;",
            l,
        )?),
        W::LocalSet(TMP),
        W::Else,
    ]);
    let file = Builtin::by_name("java/io/FileInputStream").unwrap();
    let (ty, init) = collections::constructor(class, file, "(Ljava/lang/String;)V", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(TMP),
        W::LocalGet(NAME),
        W::Call(init),
        W::End,
        W::LocalGet(TMP),
        W::LocalSet(BEAN),
        W::End,
    ]);
    // BEAN holds only the stream opened here. Cleanup ignores a null handle.
    let cleanup = Cleanup::new(BEAN, TEXT, NAME, Builtin::InputStream, l)?;
    Cleanup::begin(c);
    c.extend([
        W::LocalGet(NS),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    from_stream(class, TMP, BYTE_READER, typed, l, c)?;
    c.push(W::Else);
    from_stream(class, TMP, ENCODED_READER, typed, l, c)?;
    c.extend([W::End, W::LocalSet(RESULT)]);
    cleanup.end(c);
    c.extend([W::LocalGet(RESULT), W::Return]);
    Ok(())
}

fn from_stream<R: Read + Seek>(
    class: u32,
    stream: u32,
    create: &str,
    typed: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        W::LocalGet(0),
        W::Call(static_call(
            class,
            FACTORY,
            "newFactory",
            "()Ljavax/xml/stream/XMLInputFactory;",
            l,
        )?),
        W::LocalGet(stream),
    ]);
    if create == ENCODED_READER {
        c.push(W::LocalGet(NS));
    }
    c.push(W::Call(virtual_call(
        FACTORY,
        "createXMLStreamReader",
        create,
        l,
    )?));
    cursor(typed, l, c)
}

fn cursor<R: Read + Seek>(typed: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    if typed {
        c.push(W::LocalGet(DECLARED));
    }
    c.extend([W::Call(virtual_call(
        Builtin::Jaxb(ReaderImpl),
        "unmarshal",
        if typed { TYPED } else { STAX },
        l,
    )?)]);
    Ok(())
}

fn failure<R: Read + Seek>(
    class: u32,
    message: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    binding::fail(class, UnmarshalException, message, l, c)
}

fn read_name<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        W::LocalGet(CUR),
        W::Call(virtual_call(XML, "getLocalName", STRING, l)?),
        W::LocalSet(NAME),
        W::LocalGet(CUR),
        W::Call(virtual_call(XML, "getNamespaceURI", STRING, l)?),
        W::LocalTee(NS),
        W::RefIsNull,
        W::If(EMPTY),
        W::Call(word("", l)),
        W::LocalSet(NS),
        W::End,
    ]);
    Ok(())
}

fn matches_name<R: Read + Seek>(
    name: &str,
    ns: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    c.extend([
        W::Call(word(name, l)),
        W::LocalGet(NAME),
        W::Call(equals),
        W::Call(word(ns, l)),
        W::LocalGet(NS),
        W::Call(equals),
        W::I32And,
    ]);
    Ok(())
}

// QName resolution uses the namespace bindings at the current start tag.
// Never treat the document's type name as a loadable Java class name.
fn resolve_type<R: Read + Seek>(
    class: u32,
    models: &[Model],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let qname = Builtin::Document(D::XmlQualifiedName);
    c.extend([
        W::LocalGet(CUR),
        W::Call(word(binding::XSI, l)),
        W::Call(word("type", l)),
        W::Call(virtual_call(
            XML,
            "getAttributeValue",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(TEXT),
        W::LocalGet(CUR),
        W::Call(virtual_call(
            XML,
            "getNamespaceContext",
            "()Ljavax/xml/namespace/NamespaceContext;",
            l,
        )?),
        W::Call(static_call(
            class,
            Builtin::Jaxb(DatatypeConverter),
            "parseQName",
            "(Ljava/lang/String;Ljavax/xml/namespace/NamespaceContext;)Ljavax/xml/namespace/QName;",
            l,
        )?),
        W::LocalTee(TMP),
        W::Call(virtual_call(qname, "getLocalPart", STRING, l)?),
        W::LocalSet(NAME),
        W::LocalGet(TMP),
        W::Call(virtual_call(qname, "getNamespaceURI", STRING, l)?),
        W::LocalSet(NS),
        W::Block(EMPTY),
    ]);
    for model in models.iter().filter(|m| !m.type_name.is_empty()) {
        matches_name(&model.type_name, &model.type_namespace, l, c)?;
        c.push(W::If(EMPTY));
        binding::allowed(class, model, l, c)?;
        c.extend([
            W::LocalGet(DECLARED),
            W::Call(l.class_mirror(model.id).1),
            W::Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                l,
            )?),
            W::I32And,
            W::If(EMPTY),
            W::Call(l.class_mirror(model.id).1),
            W::LocalSet(DECLARED),
            W::Br(2),
            W::End,
            W::End,
        ]);
    }
    c.extend([W::End, W::End]);
    Ok(())
}

fn bind<R: Read + Seek>(class: u32, model: &Model, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let id = model.id;
    if l.classes.access(id) & (ABSTRACT | INTERFACE) != 0
        || !l.classes.file(id).is_some_and(|f| {
            f.methods
                .iter()
                .any(|m| m.name == "<init>" && m.descriptor == "()V")
        })
    {
        return failure(
            class,
            "Bound class requires a no-argument constructor",
            l,
            c,
        );
    }
    let name = l.classes.name(id).to_owned();
    let ty = l.allocate(id, &name)?;
    let ctor = MethodRef {
        class: name,
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let Some(init) = l.construct(id, &ctor, ty, ty)? else {
        return failure(class, "Cannot construct bound class", l, c);
    };
    c.extend([
        W::Call(l.initialize(ty)),
        l.new_object(ty),
        W::LocalTee(BEAN),
        W::Call(init),
    ]);
    super::handlers::notify(class, Some(id), BEAN, Some(PARENT), "beforeUnmarshal", l, c)?;
    for prop in model.fields.iter().filter(|p| p.kind == Kind::Attribute) {
        c.extend([
            W::LocalGet(CUR),
            W::Call(word(&prop.wires[0].namespace, l)),
            W::Call(word(&prop.wires[0].name, l)),
            W::Call(virtual_call(
                XML,
                "getAttributeValue",
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
            W::LocalTee(TEXT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
        ]);
        store(class, id, prop, &prop.wires[0], l, c)?;
        c.push(W::End);
    }
    if let Some(prop) = model.fields.iter().find(|p| p.kind == Kind::Text) {
        text_field(class, id, prop, &prop.wires[0], l, c)?;
    } else {
        children(class, model, None, l, c)?;
    }
    super::handlers::notify(class, Some(id), BEAN, Some(PARENT), "afterUnmarshal", l, c)?;
    c.extend([W::LocalGet(BEAN), W::Return]);
    Ok(())
}

// Keep the declared class on a typed JAXBElement even if xsi:type selects
// a derived value. The nested reader stops on the closing tag.
fn root<R: Read + Seek>(
    class: u32,
    id: u32,
    typed: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if typed {
        let (wrapper, wrap) =
            collections::constructor(class, Builtin::Jaxb(JAXBElement), super::SHORT, l)?;
        c.extend([
            W::StructNewDefault(wrapper),
            W::LocalTee(RESULT),
            W::LocalGet(NAME),
            W::LocalGet(DECLARED),
            W::RefNull(super::NULL_REF),
            W::Call(wrap),
        ]);
        let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
        c.extend([
            W::LocalGet(CUR),
            W::Call(word(binding::XSI, l)),
            W::Call(word("nil", l)),
            W::Call(virtual_call(
                XML,
                "getAttributeValue",
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(TEXT),
            W::Call(word("true", l)),
            W::LocalGet(TEXT),
            W::Call(equals),
            W::Call(word("1", l)),
            W::LocalGet(TEXT),
            W::Call(equals),
            W::I32Or,
            W::If(EMPTY),
            W::LocalGet(CUR),
            W::Call(virtual_call(XML, "getElementText", STRING, l)?),
            W::Drop,
            W::RefNull(super::NULL_REF),
            W::LocalSet(BEAN),
            W::Else,
        ]);
    }
    if l.classes.builtin(id) == Some(Builtin::String) {
        c.extend([
            W::LocalGet(CUR),
            W::Call(virtual_call(XML, "getElementText", STRING, l)?),
            W::LocalSet(BEAN),
        ]);
    } else {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(CUR),
            W::Call(l.class_mirror(id).1),
            if typed {
                W::LocalGet(RESULT)
            } else {
                W::RefNull(super::NULL_REF)
            },
            W::Call(virtual_call(
                Builtin::Jaxb(ReaderImpl),
                "readChild",
                CHILD,
                l,
            )?),
            W::LocalSet(BEAN),
        ]);
    }
    if typed {
        c.push(W::End);
    }
    if typed {
        c.extend([
            W::LocalGet(RESULT),
            W::LocalGet(BEAN),
            W::Call(virtual_call(
                Builtin::Jaxb(JAXBElement),
                "setValue",
                super::VALUE,
                l,
            )?),
        ]);
    } else {
        c.extend([W::LocalGet(BEAN), W::LocalSet(RESULT)]);
    }
    c.extend([
        W::LocalGet(CUR),
        W::Call(virtual_call(XML, "hasNext", "()Z", l)?),
        W::If(EMPTY),
        W::LocalGet(CUR),
        W::Call(virtual_call(XML, "next", "()I", l)?),
        W::Drop,
        W::End,
        W::LocalGet(RESULT),
        W::Return,
    ]);
    Ok(())
}

// Unknown elements are skipped as subtrees, including nested elements with
// the same name as a property. The outer loop stops at the model end tag.
fn children<R: Read + Seek>(
    class: u32,
    model: &Model,
    wrapper: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let next = virtual_call(XML, "next", "()I", l)?;
    c.extend([
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(CUR),
        W::Call(next),
        W::LocalTee(EVENT),
        W::I32Const(2),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(EVENT),
        W::I32Const(8),
        W::I32Eq,
        W::If(EMPTY),
    ]);
    failure(class, "Premature end of XML document", l, c)?;
    c.extend([
        W::End,
        W::LocalGet(EVENT),
        W::I32Const(1),
        W::I32Ne,
        W::BrIf(0),
    ]);
    read_name(l, c)?;
    for prop in model.fields.iter().filter(|p| p.kind == Kind::Element) {
        if let Some(index) = wrapper {
            if prop.index != index {
                continue;
            }
        } else if let Some((name, ns)) = &prop.wrapper {
            matches_name(name, ns, l, c)?;
            c.push(W::If(EMPTY));
            prepare_list(class, model.id, prop, l, c)?;
            children(class, model, Some(prop.index), l, c)?;
            c.extend([W::Br(1), W::End]);
            continue;
        }
        for wire in &prop.wires {
            matches_name(&wire.name, &wire.namespace, l, c)?;
            c.push(W::If(EMPTY));
            prepare_list(class, model.id, prop, l, c)?;
            if let Some(child) = wire.child {
                receiver(class, model.id, prop, l, c)?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(CUR),
                    W::Call(l.class_mirror(child).1),
                    W::LocalGet(BEAN),
                    W::Call(virtual_call(
                        Builtin::Jaxb(ReaderImpl),
                        "readChild",
                        CHILD,
                        l,
                    )?),
                ]);
                assign(model.id, prop, l, c)?;
            } else {
                text_field(class, model.id, prop, wire, l, c)?;
            }
            c.extend([W::Br(1), W::End]);
        }
    }
    c.extend([
        W::I32Const(1),
        W::LocalSet(DEPTH),
        W::Loop(EMPTY),
        W::LocalGet(CUR),
        W::Call(next),
        W::LocalTee(EVENT),
        W::I32Const(8),
        W::I32Eq,
        W::If(EMPTY),
    ]);
    failure(class, "Premature end of XML document", l, c)?;
    c.extend([
        W::End,
        W::LocalGet(DEPTH),
        W::LocalGet(EVENT),
        W::I32Const(1),
        W::I32Eq,
        W::I32Add,
        W::LocalGet(EVENT),
        W::I32Const(2),
        W::I32Eq,
        W::I32Sub,
        W::LocalTee(DEPTH),
        W::BrIf(0),
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

// When XOP is enabled a binary element can still contain inline Base64.
// Consume the entire element, including split character events, and leave
// the cursor on the enclosing end tag just as getElementText would.
fn binary<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let source = Builtin::Jaxb(AttachmentUnmarshaller);
    let next = virtual_call(XML, "next", "()I", l)?;
    c.extend([
        W::Call(word("", l)),
        W::LocalSet(TEXT),
        W::RefNull(super::NULL_REF),
        W::LocalSet(RESULT),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(CUR),
        W::Call(next),
        W::LocalTee(EVENT),
        W::I32Const(2),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(EVENT),
        W::I32Const(8),
        W::I32Eq,
        W::If(EMPTY),
    ]);
    failure(class, "Premature end of binary element", l, c)?;
    c.extend([
        W::End,
        W::LocalGet(EVENT),
        W::I32Const(1),
        W::I32Eq,
        W::If(EMPTY),
    ]);
    read_name(l, c)?;
    matches_name("Include", binding::XOP, l, c)?;
    c.extend([
        W::I32Eqz,
        W::LocalGet(RESULT),
        W::RefIsNull,
        W::I32Eqz,
        W::I32Or,
        W::If(EMPTY),
    ]);
    failure(class, "Invalid XOP include", l, c)?;
    c.push(W::End);
    super::field(class, 2, 0, c);
    c.extend([
        W::LocalGet(CUR),
        W::Call(word("", l)),
        W::Call(word("href", l)),
        W::Call(virtual_call(
            XML,
            "getAttributeValue",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(TMP),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    failure(class, "Missing XOP href", l, c)?;
    c.extend([
        W::End,
        W::LocalGet(TMP),
        W::Call(virtual_call(
            source,
            "getAttachmentAsDataHandler",
            "(Ljava/lang/String;)Ljakarta/activation/DataHandler;",
            l,
        )?),
        W::LocalTee(TMP),
        W::RefIsNull,
        W::If(EMPTY),
    ]);
    failure(class, "Missing XOP attachment", l, c)?;
    c.extend([
        W::End,
        W::LocalGet(TMP),
        W::Call(virtual_call(
            Builtin::Jaxb(DataHandler),
            "getInputStream",
            "()Ljava/io/InputStream;",
            l,
        )?),
        W::LocalSet(TMP),
    ]);
    let cleanup = Cleanup::new(TMP, NAME, NS, Builtin::InputStream, l)?;
    Cleanup::begin(c);
    c.extend([
        W::LocalGet(TMP),
        W::Call(virtual_call(
            Builtin::InputStream,
            "readAllBytes",
            "()[B",
            l,
        )?),
        W::LocalSet(RESULT),
    ]);
    cleanup.end(c);
    c.extend([
        W::LocalGet(CUR),
        W::Call(virtual_call(XML, "getElementText", STRING, l)?),
        W::Drop,
        W::Br(1),
        W::End,
    ]);
    for event in [4, 6, 12] {
        c.extend([
            W::LocalGet(EVENT),
            W::I32Const(event),
            W::I32Eq,
            W::If(EMPTY),
            W::LocalGet(TEXT),
            W::LocalGet(CUR),
            W::Call(virtual_call(XML, "getText", STRING, l)?),
            W::Call(virtual_call(
                Builtin::String,
                "concat",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(TEXT),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([W::Br(0), W::End, W::End]);
    Ok(())
}

fn text_field<R: Read + Seek>(
    class: u32,
    id: u32,
    prop: &Property,
    wire: &Wire,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let binary_element = prop.kind == Kind::Element && wire.ty == "[B" && prop.mime.is_some();
    if binary_element {
        c.extend([W::Block(EMPTY), W::Block(EMPTY)]);
        super::field(class, 2, 0, c);
        c.extend([W::RefIsNull, W::BrIf(0)]);
        super::field(class, 2, 0, c);
        c.extend([
            W::Call(virtual_call(
                Builtin::Jaxb(AttachmentUnmarshaller),
                "isXOPPackage",
                "()Z",
                l,
            )?),
            W::I32Eqz,
            W::BrIf(0),
        ]);
        binary(class, l, c)?;
        c.extend([W::LocalGet(RESULT), W::RefIsNull, W::If(EMPTY)]);
        store(class, id, prop, wire, l, c)?;
        c.push(W::Else);
        receiver(class, id, prop, l, c)?;
        c.push(W::LocalGet(RESULT));
        assign(id, prop, l, c)?;
        c.extend([W::End, W::Br(1), W::End]);
    }
    c.extend([
        W::LocalGet(CUR),
        W::Call(virtual_call(XML, "getElementText", STRING, l)?),
        W::LocalSet(TEXT),
    ]);
    store(class, id, prop, wire, l, c)?;
    if binary_element {
        c.push(W::End);
    }
    Ok(())
}

fn store<R: Read + Seek>(
    class: u32,
    id: u32,
    prop: &Property,
    wire: &Wire,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let desc = wire.ty.as_str();
    let converter = Builtin::Jaxb(DatatypeConverter);
    receiver(class, id, prop, l, c)?;
    c.push(W::LocalGet(TEXT));
    match desc {
        "Ljava/lang/String;" => {}
        "[B" | "Ljava/math/BigInteger;" | "Ljava/math/BigDecimal;" | "Ljava/util/Calendar;" => {
            let parse = match desc {
                "[B" => "parseBase64Binary",
                "Ljava/math/BigInteger;" => "parseInteger",
                "Ljava/math/BigDecimal;" => "parseDecimal",
                _ => "parseDateTime",
            };
            c.push(W::Call(static_call(
                class,
                converter,
                parse,
                &format!("(Ljava/lang/String;){desc}"),
                l,
            )?));
        }
        _ => {
            let primitive = if desc.len() == 1 {
                Primitive::of(desc.as_bytes()[0])
            } else {
                desc.strip_prefix('L')
                    .and_then(|s| s.strip_suffix(';'))
                    .and_then(Primitive::by_wrapper)
            };
            let Some(primitive) = primitive else {
                return failure(
                    class,
                    &format!("Unsupported property {} of type {desc}", wire.name),
                    l,
                    c,
                );
            };
            let parse = match primitive {
                Primitive::Byte => "parseByte",
                Primitive::Short => "parseShort",
                Primitive::Int => "parseInt",
                Primitive::Long => "parseLong",
                Primitive::Float => "parseFloat",
                Primitive::Double => "parseDouble",
                Primitive::Boolean => "parseBoolean",
                Primitive::Char => "parseUnsignedShort",
                Primitive::Void => return failure(class, "Invalid void property", l, c),
            };
            let result = if primitive == Primitive::Char {
                "I"
            } else {
                primitive.descriptor()
            };
            c.push(W::Call(static_call(
                class,
                converter,
                parse,
                &format!("(Ljava/lang/String;){result}"),
                l,
            )?));
            if desc.len() != 1 {
                c.push(W::Call(static_call(
                    class,
                    Builtin::Wrapper(primitive),
                    "valueOf",
                    &primitive.factory_descriptor(),
                    l,
                )?));
            }
        }
    }
    assign(id, prop, l, c)
}

// Initialize only on first occurrence. Preserve constructor defaults for
// absent fields and reuse mutable collections already held by the bean.
fn prepare_list<R: Read + Seek>(
    class: u32,
    id: u32,
    p: &Property,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let Some(slot) = p.repeated else {
        return Ok(());
    };
    let list = LISTS + slot;
    let (ty, init) = collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
    c.extend([W::LocalGet(list), W::RefIsNull, W::If(EMPTY)]);
    p.access.get(id, BEAN, l, c)?;
    c.extend([
        W::LocalTee(list),
        W::RefIsNull,
        W::If(EMPTY),
        W::StructNewDefault(ty),
        W::LocalTee(list),
        W::Call(init),
        W::LocalGet(BEAN),
        cast(id),
        W::LocalGet(list),
    ]);
    p.access.put(id, l, c)?;
    c.extend([
        W::Else,
        W::LocalGet(list),
        W::Call(virtual_call(COLLECTION, "clear", "()V", l)?),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn receiver<R: Read + Seek>(
    class: u32,
    id: u32,
    p: &Property,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if let Some(slot) = p.repeated {
        c.push(W::LocalGet(LISTS + slot));
    } else {
        c.extend([W::LocalGet(BEAN), cast(id)]);
    }
    if let Some(adapter) = p.adapter {
        adaptation::instance(class, adapter, TMP, l, c)?;
    }
    Ok(())
}

fn assign<R: Read + Seek>(id: u32, p: &Property, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    if p.adapter.is_some() {
        adaptation::invoke("unmarshal", l, c)?;
        if let Some(primitive) = p.primitive {
            c.push(W::Call(virtual_call(
                Builtin::Wrapper(primitive),
                &format!("{}Value", primitive.name()),
                &format!("(){}", primitive.descriptor()),
                l,
            )?));
        }
    }
    if p.repeated.is_some() {
        c.extend([
            W::Call(virtual_call(COLLECTION, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
        ]);
    } else {
        p.access.put(id, l, c)?;
    }
    Ok(())
}

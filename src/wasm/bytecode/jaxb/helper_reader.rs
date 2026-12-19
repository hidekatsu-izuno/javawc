//! JAXB's extensible SAX reader. Each instance owns one lazily-created
//! namespace-aware XMLReader, except when a SAXSource supplies its own.
use super::adaptation::{GET_KEY, SET_KEY, SET_ONE};
use super::*;
use crate::wasm::bytecode::{
    collections,
    documents::{Class as D, nonnull, virtual_call_from},
    instant::static_call,
};

use crate::wasm::bytecode::Code;
const EMPTY: BlockType = BlockType::Empty;
const READER: &str = "()Lorg/xml/sax/XMLReader;";
const HOOK: &str = "(Lorg/xml/sax/XMLReader;Lorg/xml/sax/InputSource;)Ljava/lang/Object;";
const INPUT: &str = "(Lorg/xml/sax/InputSource;)Ljava/lang/Object;";
const FILE: &str = "(Ljava/io/File;)Ljava/lang/Object;";
const URL: &str = "(Ljava/net/URL;)Ljava/lang/Object;";
const BYTES: &str = "(Ljava/io/InputStream;)Ljava/lang/Object;";
const CHARS: &str = "(Ljava/io/Reader;)Ljava/lang/Object;";
const SOURCE: &str = "(Ljavax/xml/transform/Source;)Ljava/lang/Object;";
const BASE: Builtin = J(AbstractUnmarshallerImpl);

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (AbstractUnmarshallerImpl,"<init>","()V")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"getXMLReader",READER)=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"unmarshal",HOOK)=>Op::Abstract,
    (AbstractUnmarshallerImpl,"unmarshal",INPUT|URL|FILE|BYTES|CHARS|SOURCE)=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"setEventHandler","(Ljakarta/xml/bind/ValidationEventHandler;)V")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"getEventHandler","()Ljakarta/xml/bind/ValidationEventHandler;")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"createUnmarshalException","(Lorg/xml/sax/SAXException;)Ljakarta/xml/bind/UnmarshalException;")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"setProperty","(Ljava/lang/String;Ljava/lang/Object;)V")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"getProperty","(Ljava/lang/String;)Ljava/lang/Object;")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"unmarshal","(Ljavax/xml/stream/XMLEventReader;)Ljava/lang/Object;"|"(Ljavax/xml/stream/XMLStreamReader;)Ljava/lang/Object;")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"unmarshal","(Lorg/w3c/dom/Node;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;"|"(Ljavax/xml/transform/Source;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;"|"(Ljavax/xml/stream/XMLStreamReader;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;"|"(Ljavax/xml/stream/XMLEventReader;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"setSchema","(Ljavax/xml/validation/Schema;)V")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"getSchema","()Ljavax/xml/validation/Schema;")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"setAdapter",SET_ONE|SET_KEY)=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"getAdapter",GET_KEY)=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"setAttachmentUnmarshaller","(Ljakarta/xml/bind/attachment/AttachmentUnmarshaller;)V")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"getAttachmentUnmarshaller","()Ljakarta/xml/bind/attachment/AttachmentUnmarshaller;")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"setListener","(Ljakarta/xml/bind/Unmarshaller$Listener;)V")=>Op::HelperReader,
    (AbstractUnmarshallerImpl,"getListener","()Ljakarta/xml/bind/Unmarshaller$Listener;")=>Op::HelperReader,
}

pub(super) fn flags(name: &str, desc: &str) -> u16 {
    match (name, desc) {
        ("<init>" | "getXMLReader" | "createUnmarshalException", _) => PROTECTED,
        ("unmarshal", HOOK) => PROTECTED | ABSTRACT,
        ("unmarshal", INPUT | URL | FILE | BYTES | CHARS) => PUBLIC | FINAL,
        _ => PUBLIC,
    }
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let desc = m.descriptor.as_str();
    match (m.name.as_str(), desc) {
        ("<init>" | "setEventHandler", _) => {
            c.extend([W::LocalGet(0), cast(class)]);
            if m.name == "setEventHandler" {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
            }
            c.push(W::StructNewDefault(
                l.builtin_instance(J(DefaultValidationEventHandler)),
            ));
            if m.name == "setEventHandler" {
                c.extend([W::Else, W::LocalGet(1), W::End]);
            }
            c.push(set(class, 0));
        }
        ("getEventHandler", _) => field(class, 0, 0, c),
        ("getXMLReader", _) => {
            field(class, 1, 0, c);
            c.extend([W::RefIsNull, W::If(EMPTY)]);
            exceptions::open_catch(c);
            let factory = Builtin::Document(D::SaxFactory);
            c.extend([
                W::Call(static_call(
                    class,
                    factory,
                    "newInstance",
                    "()Ljavax/xml/parsers/SAXParserFactory;",
                    l,
                )?),
                W::LocalTee(1),
                W::I32Const(1),
                W::Call(virtual_call(factory, "setNamespaceAware", "(Z)V", l)?),
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                W::Call(virtual_call(
                    factory,
                    "newSAXParser",
                    "()Ljavax/xml/parsers/SAXParser;",
                    l,
                )?),
                W::Call(virtual_call(
                    Builtin::Document(D::SaxParser),
                    "getXMLReader",
                    READER,
                    l,
                )?),
                set(class, 1),
                W::Br(2),
            ]);
            exceptions::close_catch(c);
            c.push(W::LocalSet(1));
            for name in [
                "org/xml/sax/SAXException",
                "javax/xml/parsers/ParserConfigurationException",
            ] {
                let ty = l.classes.load(name)?;
                c.push(W::LocalGet(1));
                l.type_test(ty, c);
            }
            let (ty, init) =
                collections::constructor(class, J(JAXBException), "(Ljava/lang/Throwable;)V", l)?;
            c.extend([
                W::I32Or,
                W::If(EMPTY),
                W::StructNewDefault(ty),
                W::LocalTee(2),
                W::LocalGet(1),
                W::Call(init),
                W::LocalGet(2),
                W::Throw(exceptions::TAG),
                W::End,
                W::LocalGet(1),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
            field(class, 1, 0, c);
            return Ok(vec![PAYLOAD; 2]);
        }
        ("createUnmarshalException", _) => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Document(D::SaxError),
                    "getException",
                    "()Ljava/lang/Exception;",
                    l,
                )?),
                W::LocalSet(2),
            ]);
            for (kind, exit) in [
                (J(UnmarshalException), W::Return),
                (Builtin::RuntimeException, W::Throw(exceptions::TAG)),
            ] {
                let ty = l.classes.load_builtin(kind);
                c.push(W::LocalGet(2));
                l.type_test(ty, c);
                c.extend([W::If(EMPTY), W::LocalGet(2), exit, W::End]);
            }
            let (ty, init) = collections::constructor(
                class,
                J(UnmarshalException),
                "(Ljava/lang/Throwable;)V",
                l,
            )?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(3),
                W::LocalGet(2),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(1),
                W::Else,
                W::LocalGet(2),
                W::End,
                W::Call(init),
                W::LocalGet(3),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        ("setProperty" | "getProperty", _) => {
            nonnull_with(1, Builtin::IllegalArgumentException, l, c);
            let setter = m.name == "setProperty";
            let (ty, init) = collections::constructor(
                class,
                J(PropertyException),
                if setter {
                    "(Ljava/lang/String;Ljava/lang/Object;)V"
                } else {
                    "(Ljava/lang/String;)V"
                },
                l,
            )?;
            c.extend([W::StructNewDefault(ty), W::LocalTee(0), W::LocalGet(1)]);
            if setter {
                c.push(W::LocalGet(2));
            }
            c.extend([W::Call(init), W::LocalGet(0), W::Throw(exceptions::TAG)]);
        }
        ("setAdapter", SET_ONE) => {
            nonnull_with(1, Builtin::IllegalArgumentException, l, c);
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    l,
                )?),
                W::LocalGet(1),
                W::Call(virtual_call(BASE, "setAdapter", SET_KEY, l)?),
            ]);
        }
        ("unmarshal", INPUT | URL | FILE | BYTES | CHARS | SOURCE) => {
            nonnull_with(1, Builtin::IllegalArgumentException, l, c);
            return unmarshal(class, desc, l, c);
        }
        // JAXB defines the optional StAX, typed, adapter, listener and
        // schema operations on this base class to reject unsupported use.
        _ => c.extend(exceptions::throw_new(
            l.exception(Builtin::UnsupportedOperationException),
        )),
    }
    Ok(vec![])
}

fn unmarshal<R: Read + Seek>(
    class: u32,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let input = Builtin::Document(D::InputSource);
    let reader = virtual_call_from(class, BASE, "getXMLReader", READER, l)?;
    let hook = virtual_call_from(class, BASE, "unmarshal", HOOK, l)?;
    match desc {
        INPUT => c.extend([
            W::LocalGet(0),
            W::LocalGet(0),
            W::Call(reader),
            W::LocalGet(1),
            W::Call(hook),
        ]),
        SOURCE => {
            let sax = Builtin::Document(D::SaxSource);
            let dom = Builtin::Document(D::DomSource);
            let id = l.classes.load_builtin(dom);
            c.push(W::LocalGet(1));
            l.type_test(id, c);
            c.extend([
                W::If(EMPTY),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(dom, "getNode", "()Lorg/w3c/dom/Node;", l)?),
                W::Call(virtual_call(
                    J(Unmarshaller),
                    "unmarshal",
                    "(Lorg/w3c/dom/Node;)Ljava/lang/Object;",
                    l,
                )?),
                W::Return,
                W::End,
            ]);
            let id = l.classes.load_builtin(sax);
            c.push(W::LocalGet(1));
            l.type_test(id, c);
            c.extend([
                W::If(EMPTY),
                W::LocalGet(1),
                W::Call(virtual_call(sax, "getXMLReader", READER, l)?),
                W::LocalTee(2),
                W::RefIsNull,
                W::If(EMPTY),
                W::LocalGet(0),
                W::Call(reader),
                W::LocalSet(2),
                W::End,
                W::LocalGet(0),
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(virtual_call(
                    sax,
                    "getInputSource",
                    "()Lorg/xml/sax/InputSource;",
                    l,
                )?),
                W::Call(hook),
                W::Return,
                W::End,
            ]);
            let stream = Builtin::Document(D::StreamSource);
            let id = l.classes.load_builtin(stream);
            c.push(W::LocalGet(1));
            l.type_test(id, c);
            c.extend([W::I32Eqz, W::If(EMPTY)]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::IllegalArgumentException),
            ));
            let (ty, init) = collections::constructor(class, input, "()V", l)?;
            c.extend([
                W::End,
                W::StructNewDefault(ty),
                W::LocalTee(2),
                W::Call(init),
            ]);
            for (get, setter, ty) in [
                ("getSystemId", "setSystemId", "Ljava/lang/String;"),
                ("getInputStream", "setByteStream", "Ljava/io/InputStream;"),
                ("getReader", "setCharacterStream", "Ljava/io/Reader;"),
            ] {
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(stream, get, &format!("(){ty}"), l)?),
                    W::Call(virtual_call(input, setter, &format!("({ty})V"), l)?),
                ]);
            }
            c.extend([
                W::LocalGet(0),
                W::LocalGet(2),
                W::Call(virtual_call(BASE, "unmarshal", INPUT, l)?),
            ]);
        }
        FILE => {
            let (file, open) = collections::constructor(
                class,
                Builtin::by_name("java/io/FileInputStream").unwrap(),
                "(Ljava/io/File;)V",
                l,
            )?;
            let (buf, init) = collections::constructor(
                class,
                Builtin::BufferedInputStream,
                "(Ljava/io/InputStream;)V",
                l,
            )?;
            exceptions::open_catch(c);
            c.extend([
                W::StructNewDefault(file),
                W::LocalTee(2),
                W::LocalGet(1),
                W::Call(open),
                W::StructNewDefault(buf),
                W::LocalTee(3),
                W::LocalGet(2),
                W::Call(init),
                W::LocalGet(0),
                W::LocalGet(3),
                W::Call(virtual_call(BASE, "unmarshal", BYTES, l)?),
                W::Return,
            ]);
            exceptions::close_catch(c);
            let missing = l.classes.load("java/io/FileNotFoundException")?;
            c.push(W::LocalTee(2));
            l.type_test(missing, c);
            c.push(W::If(EMPTY));
            let ex = l.exception(Builtin::IllegalArgumentException);
            c.push(W::LocalGet(2));
            let message =
                virtual_call(Builtin::Throwable, "getMessage", "()Ljava/lang/String;", l)?;
            c.extend([W::Call(message), W::LocalSet(3)]);
            exceptions::throw_new_with_message(ex, W::LocalGet(3), c);
            c.extend([W::End, W::LocalGet(2), W::Throw(exceptions::TAG)]);
            return Ok(vec![PAYLOAD; 2]);
        }
        _ => {
            let signature = match desc {
                URL => "(Ljava/lang/String;)V",
                BYTES => "(Ljava/io/InputStream;)V",
                _ => "(Ljava/io/Reader;)V",
            };
            let (ty, init) = collections::constructor(class, input, signature, l)?;
            c.extend([W::StructNewDefault(ty), W::LocalTee(2), W::LocalGet(1)]);
            if desc == URL {
                c.push(W::Call(virtual_call(
                    Builtin::Url,
                    "toExternalForm",
                    "()Ljava/lang/String;",
                    l,
                )?));
            }
            c.extend([
                W::Call(init),
                W::LocalGet(0),
                W::LocalGet(2),
                W::Call(virtual_call(BASE, "unmarshal", INPUT, l)?),
            ]);
        }
    }
    Ok(vec![PAYLOAD])
}

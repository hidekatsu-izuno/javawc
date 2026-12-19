//! Binder keeps DOM and Java identities local to each binder, independent
//! of object equality. Use JAXP for namespace-preserving DOM conversion.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    documents::Class as D,
    instant::static_call,
};
use Builtin::Document as Xml;
use W::{Call, LocalGet as Get, LocalSet as Set, LocalTee as Tee};
use crate::wasm::bytecode::Code;
const EMPTY: BlockType = BlockType::Empty;
const IAE: Builtin = Builtin::IllegalArgumentException;
const MAP: Builtin = Builtin::Collections(C::Map);
const NODE: Builtin = Xml(D::Node);
const DOC: Builtin = Xml(D::Document);
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const TYPED: &str = "(Ljava/lang/Object;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;";
const WRITE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)V";
const CREATE: &str = "()Ljakarta/xml/bind/Binder;";
const CREATE_TYPED: &str = "(Ljava/lang/Class;)Ljakarta/xml/bind/Binder;";
const NODE_INIT: &str = "(Lorg/w3c/dom/Node;)V";
const WRITER: u32 = 0;
const READER: u32 = 1;
const JAVA: u32 = 2;
const XML: u32 = 3;
const SCHEMA: u32 = 4;
const NEW: u32 = 3;
const BEAN: u32 = 4;
const ROOT: u32 = 5;
const SOURCE: u32 = 6;
const RESULT: u32 = 7;
const TEXT: u32 = 8;
const INPUT: u32 = 9;
const OLD: u32 = 10;
const TMP: u32 = 11;
runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (JAXBContext|ContextImpl,"createBinder",CREATE|CREATE_TYPED)=>Op::Binder,
    (Binder,"<init>","()V")=>Op::Noop,
    (Binder|BinderImpl,"unmarshal",GET|TYPED)=>if class==Binder{Op::Abstract}else{Op::Binder},
    (Binder|BinderImpl,"marshal",WRITE)=>if class==Binder{Op::Abstract}else{Op::Binder},
    (Binder|BinderImpl,"getXMLNode"|"getJAXBNode"|"updateJAXB",GET)=>if class==Binder{Op::Abstract}else{Op::Binder},
    (Binder|BinderImpl,"updateXML",GET|PUT)=>if class==Binder{Op::Abstract}else{Op::Binder},
    (Binder|BinderImpl,"getSchema","()Ljavax/xml/validation/Schema;")=>if class==Binder{Op::Abstract}else{Op::Get(SCHEMA)},
    (Binder|BinderImpl,"setSchema","(Ljavax/xml/validation/Schema;)V")=>if class==Binder{Op::Abstract}else{Op::Set(SCHEMA)},
    (Binder|BinderImpl,"getEventHandler","()Ljakarta/xml/bind/ValidationEventHandler;")=>if class==Binder{Op::Abstract}else{Op::Binder},
    (Binder|BinderImpl,"setEventHandler","(Ljakarta/xml/bind/ValidationEventHandler;)V")=>if class==Binder{Op::Abstract}else{Op::Binder},
    (Binder|BinderImpl,"setProperty","(Ljava/lang/String;Ljava/lang/Object;)V")=>if class==Binder{Op::Abstract}else{Op::Binder},
    (Binder|BinderImpl,"getProperty","(Ljava/lang/String;)Ljava/lang/Object;")=>if class==Binder{Op::Abstract}else{Op::Binder},
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let name = m.name.as_str();
    let desc = m.descriptor.as_str();
    match name {
        "createBinder" => {
            if l.classes.builtin(class) == Some(J(JAXBContext)) {
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::UnsupportedOperationException),
                ));
                return Ok(vec![]);
            }
            if desc == CREATE_TYPED {
                let id = l.classes.load_builtin(NODE);
                c.extend([
                    Get(1),
                    Call(l.class_mirror(id).1),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(EMPTY),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::UnsupportedOperationException),
                ));
                c.push(W::End);
            }
            c.extend([
                Get(0),
                Call(virtual_call(
                    J(JAXBContext),
                    "createMarshaller",
                    "()Ljakarta/xml/bind/Marshaller;",
                    l,
                )?),
                Get(0),
                Call(virtual_call(
                    J(JAXBContext),
                    "createUnmarshaller",
                    "()Ljakarta/xml/bind/Unmarshaller;",
                    l,
                )?),
            ]);
            let (ty, init) = collections::constructor(
                class,
                Builtin::Collections(C::IdentityHashMap),
                "()V",
                l,
            )?;
            for _ in 0..2 {
                c.extend([W::StructNewDefault(ty), Tee(2), Call(init), Get(2)]);
            }
            c.extend([
                W::RefNull(NULL_REF),
                W::StructNew(l.builtin_instance(J(BinderImpl))),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        "getJAXBNode" | "getXMLNode" => {
            nonnull_with(1, IAE, l, c);
            field(class, if name == "getXMLNode" { JAVA } else { XML }, 0, c);
            c.extend([Get(1), Call(virtual_call(MAP, "get", GET, l)?)]);
        }
        "setEventHandler" | "getEventHandler" | "setProperty" | "getProperty" => {
            if name == "setEventHandler" {
                field(class, READER, 0, c);
                c.extend([Get(1), Call(virtual_call(J(Unmarshaller), name, desc, l)?)]);
            }
            field(class, WRITER, 0, c);
            if name != "getEventHandler" {
                c.push(Get(1));
            }
            if name == "setProperty" {
                c.push(Get(2));
            }
            c.push(Call(virtual_call(J(Marshaller), name, desc, l)?));
        }
        _ => {
            nonnull_with(1, IAE, l, c);
            if name == "marshal" || name == "updateXML" {
                if desc == GET {
                    field(class, JAVA, 0, c);
                    c.extend([Get(1), Call(virtual_call(MAP, "get", GET, l)?), Set(2)]);
                }
                nonnull_with(2, IAE, l, c);
                write(class, name == "updateXML", l, c)?;
            } else {
                if desc == TYPED {
                    nonnull_with(2, IAE, l, c);
                }
                read(class, name == "updateJAXB", desc == TYPED, l, c)?;
                // The reference binder records the node consumed by the reader.
                // Writing a replacement node does not rebind the original bean.
                associate(class, l, c)?;
            }
            if name == "updateXML" {
                c.push(Get(ROOT));
            } else if name != "marshal" {
                c.push(Get(BEAN));
            }
            return Ok(vec![PAYLOAD; 10]);
        }
    }
    Ok(vec![])
}

fn construct<R: Read + Seek>(
    class: u32,
    ty: D,
    slot: u32,
    arg: Option<(&str, u32)>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (id, init) = collections::constructor(class, Xml(ty), arg.map_or("()V", |a| a.0), l)?;
    c.extend([W::StructNewDefault(id), Tee(slot)]);
    if let Some((_, v)) = arg {
        c.push(Get(v));
    }
    c.push(Call(init));
    Ok(())
}

fn transform<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let factory = Xml(D::TransformFactory);
    c.extend([
        Call(static_call(
            class,
            factory,
            "newInstance",
            "()Ljavax/xml/transform/TransformerFactory;",
            l,
        )?),
        Call(virtual_call(
            factory,
            "newTransformer",
            "()Ljavax/xml/transform/Transformer;",
            l,
        )?),
        Get(SOURCE),
        Get(RESULT),
        Call(virtual_call(
            Xml(D::Transformer),
            "transform",
            "(Ljavax/xml/transform/Source;Ljavax/xml/transform/Result;)V",
            l,
        )?),
    ]);
    Ok(())
}
fn stream<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        Get(TEXT),
        Call(virtual_call(
            Xml(D::StringWriter),
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        Set(TMP),
    ]);
    construct(
        class,
        D::StringReader,
        INPUT,
        Some(("(Ljava/lang/String;)V", TMP)),
        l,
        c,
    )?;
    construct(
        class,
        D::StreamSource,
        SOURCE,
        Some(("(Ljava/io/Reader;)V", INPUT)),
        l,
        c,
    )
}
fn root<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(Call(virtual_call(
        DOC,
        "getDocumentElement",
        "()Lorg/w3c/dom/Element;",
        l,
    )?));
    Ok(())
}
fn write<R: Read + Seek>(class: u32, update: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    construct(class, D::StringWriter, TEXT, None, l, c)?;
    field(class, WRITER, 0, c);
    c.extend([
        Get(1),
        Tee(BEAN),
        Get(TEXT),
        Call(virtual_call(
            J(Marshaller),
            "marshal",
            "(Ljava/lang/Object;Ljava/io/Writer;)V",
            l,
        )?),
    ]);
    stream(class, l, c)?;
    construct(class, D::DomResult, RESULT, None, l, c)?;
    transform(class, l, c)?;
    c.extend([
        Get(2),
        Call(virtual_call(NODE, "getNodeType", "()S", l)?),
        W::I32Const(9),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        Get(2),
        W::Else,
        Get(2),
        Call(virtual_call(
            NODE,
            "getOwnerDocument",
            "()Lorg/w3c/dom/Document;",
            l,
        )?),
        W::End,
        Get(RESULT),
        Call(virtual_call(
            Xml(D::DomResult),
            "getNode",
            "()Lorg/w3c/dom/Node;",
            l,
        )?),
    ]);
    root(l, c)?;
    c.extend([
        W::I32Const(1),
        Call(virtual_call(
            DOC,
            "importNode",
            "(Lorg/w3c/dom/Node;Z)Lorg/w3c/dom/Node;",
            l,
        )?),
        Set(ROOT),
        Get(2),
    ]);
    if update {
        c.extend([
            Call(virtual_call(
                NODE,
                "getParentNode",
                "()Lorg/w3c/dom/Node;",
                l,
            )?),
            Get(ROOT),
            Get(2),
            Call(virtual_call(
                NODE,
                "replaceChild",
                "(Lorg/w3c/dom/Node;Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;",
                l,
            )?),
            W::Drop,
        ]);
    } else {
        c.extend([
            Get(ROOT),
            Call(virtual_call(
                NODE,
                "appendChild",
                "(Lorg/w3c/dom/Node;)Lorg/w3c/dom/Node;",
                l,
            )?),
            W::Drop,
        ]);
    }
    Ok(())
}

fn read<R: Read + Seek>(
    class: u32,
    update: bool,
    typed: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        Get(1),
        Call(virtual_call(NODE, "getNodeType", "()S", l)?),
        W::I32Const(9),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        Get(1),
    ]);
    root(l, c)?;
    c.extend([W::Else, Get(1), W::End, Set(ROOT)]);
    construct(class, D::DomSource, SOURCE, Some((NODE_INIT, ROOT)), l, c)?;
    construct(class, D::StringWriter, TEXT, None, l, c)?;
    construct(
        class,
        D::StreamResult,
        RESULT,
        Some(("(Ljava/io/Writer;)V", TEXT)),
        l,
        c,
    )?;
    transform(class, l, c)?;
    stream(class, l, c)?;
    field(class, READER, 0, c);
    c.push(Get(SOURCE));
    let desc = if typed {
        c.push(Get(2));
        "(Ljavax/xml/transform/Source;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;"
    } else {
        "(Ljavax/xml/transform/Source;)Ljava/lang/Object;"
    };
    c.extend([
        Call(virtual_call(J(Unmarshaller), "unmarshal", desc, l)?),
        Tee(NEW),
        Set(BEAN),
    ]);
    if update {
        field(class, XML, 0, c);
        c.extend([
            Get(ROOT),
            Call(virtual_call(MAP, "get", GET, l)?),
            Tee(OLD),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
            W::Block(EMPTY),
        ]);
        // Preserve the original bean's identity, including existing references
        // held outside this binder. Route JavaBeans properties through setters.
        for model in binding::models(l)? {
            c.push(Get(OLD));
            l.type_test(model.id, c);
            c.push(Get(NEW));
            l.type_test(model.id, c);
            c.extend([W::I32And, W::If(EMPTY)]);
            for p in &model.fields {
                if matches!(p.access, members::Access::Methods { set: None, .. }) {
                    continue;
                }
                c.extend([Get(OLD), cast(model.id)]);
                p.access.get(model.id, NEW, l, c)?;
                p.access.put(model.id, l, c)?;
            }
            c.extend([Get(OLD), Set(BEAN), W::Br(1), W::End]);
        }
        c.extend([W::End, W::End]);
    }
    Ok(())
}

fn associate<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let get = virtual_call(MAP, "get", GET, l)?;
    let remove = virtual_call(MAP, "remove", GET, l)?;
    let put = virtual_call(MAP, "put", PUT, l)?;
    for (index, key, other) in [(JAVA, BEAN, XML), (XML, ROOT, JAVA)] {
        field(class, index, 0, c);
        c.extend([
            Get(key),
            Call(get),
            Tee(TMP),
            W::RefIsNull,
            W::I32Eqz,
            W::If(EMPTY),
        ]);
        field(class, other, 0, c);
        c.extend([Get(TMP), Call(remove), W::Drop, W::End]);
    }
    for (index, key, value) in [(JAVA, BEAN, ROOT), (XML, ROOT, BEAN)] {
        field(class, index, 0, c);
        c.extend([Get(key), Get(value), Call(put), W::Drop]);
    }
    c.push(Get(BEAN));
    let wrapper = l.classes.load_builtin(J(JAXBElement));
    l.type_test(wrapper, c);
    c.extend([
        W::If(EMPTY),
        Get(BEAN),
        Call(virtual_call(
            J(JAXBElement),
            "getValue",
            "()Ljava/lang/Object;",
            l,
        )?),
        Tee(TMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    field(class, JAVA, 0, c);
    c.extend([Get(TMP), Get(ROOT), Call(put), W::Drop, W::End, W::End]);
    Ok(())
}

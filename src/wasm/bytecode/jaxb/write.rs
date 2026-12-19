//! Write JAXB properties using the runtime XML stream writer. The
//! caller owns the supplied stream, so finish our document without closing it.
use super::binding::{self, Kind, Model, Property, Wire};
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections::Class as C, concat::word, documents::Class as D,
    instant::static_call,
};

const WRITER: Builtin = Builtin::Document(D::XmlStreamWriter);
const FACTORY: Builtin = Builtin::Document(D::XmlOutputFactory);
const OUT: &str = "(Ljava/lang/Object;Ljava/io/OutputStream;)V";
const TEXT: &str = "(Ljava/lang/Object;Ljava/io/Writer;)V";
const STAX: &str = "(Ljava/lang/Object;Ljavax/xml/stream/XMLStreamWriter;)V";
const RESULT: &str = "(Ljava/lang/Object;Ljavax/xml/transform/Result;)V";
const FIELDS: &str = "(Ljava/lang/Object;Ljavax/xml/stream/XMLStreamWriter;Ljava/lang/String;[Ljava/lang/Object;Ljava/lang/Class;)V";
const STR: &str = "(Ljava/lang/String;)V";
const TWO: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const EMPTY: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (Marshaller|WriterImpl,"getAttachmentMarshaller","()Ljakarta/xml/bind/attachment/AttachmentMarshaller;")=>if class==Marshaller{Op::Abstract}else{Op::Write},
    (Marshaller|WriterImpl,"setAttachmentMarshaller","(Ljakarta/xml/bind/attachment/AttachmentMarshaller;)V")=>if class==Marshaller{Op::Abstract}else{Op::Write},
    (WriterImpl,"writeFields",FIELDS)=>Op::Write,
    (Marshaller|WriterImpl,"marshal",OUT|TEXT|STAX|RESULT)=>if class==Marshaller{Op::Abstract}else{Op::Write},
    (Marshaller|WriterImpl,"setProperty","(Ljava/lang/String;Ljava/lang/Object;)V")=>if class==Marshaller{Op::Abstract}else{Op::Write},
    (Marshaller|WriterImpl,"getProperty","(Ljava/lang/String;)Ljava/lang/Object;")=>if class==Marshaller{Op::Abstract}else{Op::Write},
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match m.name.as_str() {
        "getAttachmentMarshaller" => {
            super::field(class, 4, 0, c);
            return Ok(vec![]);
        }
        "setAttachmentMarshaller" => {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                super::set(class, 4),
            ]);
            return Ok(vec![]);
        }
        _ => {}
    }
    nonnull_with(1, Builtin::IllegalArgumentException, l, c);
    if m.name == "writeFields" {
        // A path node holds the bean and its parent. Compare by identity,
        // allowing shared children on different branches of the tree.
        let array = l.classes.load("[Ljava/lang/Object;")?;
        c.extend([
            W::LocalGet(4),
            W::LocalSet(10),
            W::Block(EMPTY),
            W::Loop(EMPTY),
            W::LocalGet(10),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(10),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::LocalGet(1),
            W::RefEq,
            W::If(EMPTY),
        ]);
        binding::fail(class, MarshalException, "Cycle in JAXB object graph", l, c)?;
        c.extend([
            W::End,
            W::LocalGet(10),
            cast(array),
            W::I32Const(1),
            W::ArrayGet(array),
            W::LocalSet(10),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(1),
            W::LocalGet(4),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 2,
            },
            W::LocalSet(4),
        ]);
        for model in binding::models(l)? {
            c.push(W::LocalGet(1));
            l.type_test(model.id, c);
            c.push(W::If(EMPTY));
            binding::allowed(class, &model, l, c)?;
            c.extend([
                W::If(EMPTY),
                W::LocalGet(5),
                W::Call(l.class_mirror(model.id).1),
                W::RefEq,
                W::I32Eqz,
                W::If(EMPTY),
            ]);
            write_type(class, &model, l, c)?;
            c.push(W::End);
            handlers::notify(class, Some(model.id), 1, None, "beforeMarshal", l, c)?;
            fields(class, &model, l, c)?;
            handlers::notify(class, Some(model.id), 1, None, "afterMarshal", l, c)?;
            c.push(W::Return);
            c.push(W::End);
            c.push(W::End);
        }
        binding::fail(class, MarshalException, "Unknown nested JAXB type", l, c)?;
        return Ok(vec![PAYLOAD; 5]);
    }
    if m.name != "marshal" {
        let setter = m.name == "setProperty";
        let boolean = Builtin::Wrapper(Primitive::Boolean);
        for (slot, key) in [
            (1, "jaxb.fragment"),
            (2, "jaxb.formatted.output"),
            (3, "jaxb.encoding"),
        ] {
            c.extend([
                W::LocalGet(1),
                W::Call(word(key, l)),
                W::Call(l.string_equals()),
                W::If(EMPTY),
            ]);
            if setter {
                if slot == 3 {
                    c.extend([
                        W::Call(word("UTF-8", l)),
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Builtin::String,
                            "equals",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?),
                        W::If(EMPTY),
                        W::Return,
                        W::End,
                    ]);
                } else {
                    let ty = l.classes.load_builtin(boolean);
                    c.push(W::LocalGet(2));
                    l.type_test(ty, c);
                    c.extend([
                        W::If(EMPTY),
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(2),
                        W::Call(virtual_call(boolean, "booleanValue", "()Z", l)?),
                        set(class, slot),
                        W::Return,
                        W::End,
                    ]);
                }
            } else {
                if slot == 3 {
                    c.push(W::Call(word("UTF-8", l)));
                } else {
                    field(class, slot, 0, c);
                    c.push(W::Call(static_call(
                        class,
                        boolean,
                        "valueOf",
                        "(Z)Ljava/lang/Boolean;",
                        l,
                    )?));
                }
                c.push(W::Return);
            }
            c.push(W::End);
        }
        binding::fail(
            class,
            PropertyException,
            "Unsupported JAXB property or value",
            l,
            c,
        )?;
        return Ok(vec![]);
    }
    nonnull_with(2, Builtin::IllegalArgumentException, l, c);
    let desc = m.descriptor.as_str();
    if desc != STAX {
        let create = match desc {
            OUT => "(Ljava/io/OutputStream;)Ljavax/xml/stream/XMLStreamWriter;",
            TEXT => "(Ljava/io/Writer;)Ljavax/xml/stream/XMLStreamWriter;",
            _ => "(Ljavax/xml/transform/Result;)Ljavax/xml/stream/XMLStreamWriter;",
        };
        c.extend([
            W::Call(static_call(
                class,
                FACTORY,
                "newFactory",
                "()Ljavax/xml/stream/XMLOutputFactory;",
                l,
            )?),
            W::LocalGet(2),
            W::Call(virtual_call(FACTORY, "createXMLStreamWriter", create, l)?),
            W::LocalSet(2),
        ]);
    }
    let element = l.classes.load_builtin(J(JAXBElement));
    c.push(W::LocalGet(1));
    l.type_test(element, c);
    c.push(W::If(EMPTY));
    handlers::notify(class, None, 1, None, "beforeMarshal", l, c)?;
    wrapped(class, l, c)?;
    handlers::notify(class, None, 1, None, "afterMarshal", l, c)?;
    c.extend([W::Return, W::End]);
    for model in binding::models(l)?.into_iter().filter(|m| m.root) {
        c.push(W::LocalGet(1));
        l.type_test(model.id, c);
        c.push(W::If(EMPTY));
        binding::allowed(class, &model, l, c)?;
        c.push(W::If(EMPTY));
        // The RI dispatches both the document root and its content.
        handlers::notify(class, Some(model.id), 1, None, "beforeMarshal", l, c)?;
        write(class, &model, l, c)?;
        handlers::notify(class, Some(model.id), 1, None, "afterMarshal", l, c)?;
        c.extend([W::Return, W::End, W::End]);
    }
    binding::fail(
        class,
        MarshalException,
        "Class is not known to this JAXB context",
        l,
        c,
    )?;
    Ok(vec![PAYLOAD; 4])
}

fn call<R: Read + Seek>(method: &str, desc: &str, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(W::Call(virtual_call(WRITER, method, desc, l)?));
    Ok(())
}
fn indent<R: Read + Seek>(class: u32, s: &str, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(class, 2, 0, c);
    c.extend([W::If(EMPTY), W::LocalGet(2), W::Call(word(s, l))]);
    call("writeCharacters", STR, l, c)?;
    c.push(W::End);
    Ok(())
}
fn start<R: Read + Seek>(
    name: &str,
    ns: &str,
    nested: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([W::LocalGet(2), W::Call(word(name, l))]);
    call("writeStartElement", STR, l, c)?;
    if nested {
        c.extend([
            W::LocalGet(3),
            W::Call(word(ns, l)),
            W::Call(l.string_equals()),
            W::I32Eqz,
            W::If(EMPTY),
        ]);
    }
    if nested || !ns.is_empty() {
        c.extend([W::LocalGet(2), W::Call(word(ns, l))]);
        call("writeDefaultNamespace", STR, l, c)?;
    }
    if nested {
        c.push(W::End);
    }
    Ok(())
}

fn begin<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    field(class, 1, 0, c);
    c.extend([
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(2),
        W::Call(word("UTF-8", l)),
        W::Call(word("1.0", l)),
    ]);
    call("writeStartDocument", TWO, l, c)?;
    indent(class, "\n", l, c)?;
    c.push(W::End);
    Ok(())
}

fn write<R: Read + Seek>(class: u32, m: &Model, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    begin(class, l, c)?;
    start(&m.name, &m.namespace, false, l, c)?;
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(word(&m.namespace, l)),
        W::RefNull(NULL_REF),
        W::Call(l.class_mirror(m.id).1),
        W::Call(virtual_call(J(WriterImpl), "writeFields", FIELDS, l)?),
    ]);
    finish(class, l, c)
}

fn finish<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(W::LocalGet(2));
    call("writeEndElement", "()V", l, c)?;
    field(class, 1, 0, c);
    c.extend([W::I32Eqz, W::If(EMPTY), W::LocalGet(2)]);
    call("writeEndDocument", "()V", l, c)?;
    c.extend([W::End, W::LocalGet(2)]);
    call("flush", "()V", l, c)
}

// An explicit JAXBElement supplies its own root QName. Keep the declared
// class separate from the runtime value for xsi:type substitution.
fn wrapped<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let qname = Builtin::Document(D::XmlQualifiedName);
    let elem = J(JAXBElement);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            elem,
            "getName",
            "()Ljavax/xml/namespace/QName;",
            l,
        )?),
        W::LocalTee(3),
        W::Call(virtual_call(qname, "getNamespaceURI", STRING, l)?),
        W::LocalSet(4),
        W::LocalGet(1),
        W::Call(virtual_call(elem, "getDeclaredType", TYPE, l)?),
        W::LocalSet(5),
        W::LocalGet(1),
        W::Call(virtual_call(elem, "getValue", OBJ, l)?),
        W::LocalSet(6),
    ]);
    begin(class, l, c)?;
    c.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(qname, "getLocalPart", STRING, l)?),
    ]);
    call("writeStartElement", STR, l, c)?;
    c.extend([
        W::LocalGet(4),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(2),
        W::LocalGet(4),
    ]);
    call("writeDefaultNamespace", STR, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(elem, "isNil", "()Z", l)?),
        W::If(EMPTY),
    ]);
    let xsi = word(binding::XSI, l);
    let prefix = word("xsi", l);
    c.extend([W::LocalGet(2), W::Call(prefix), W::Call(xsi)]);
    call("writeNamespace", TWO, l, c)?;
    c.extend([
        W::LocalGet(2),
        W::Call(prefix),
        W::Call(xsi),
        W::Call(word("nil", l)),
        W::Call(word("true", l)),
    ]);
    call(
        "writeAttribute",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        l,
        c,
    )?;
    c.extend([W::Else, W::LocalGet(6)]);
    let string = l.classes.load_builtin(Builtin::String);
    l.type_test(string, c);
    c.extend([W::If(EMPTY), W::LocalGet(2), W::LocalGet(6)]);
    call("writeCharacters", STR, l, c)?;
    c.extend([
        W::Else,
        W::LocalGet(0),
        W::LocalGet(6),
        W::LocalGet(2),
        W::LocalGet(4),
        W::RefNull(NULL_REF),
        W::LocalGet(5),
        W::Call(virtual_call(J(WriterImpl), "writeFields", FIELDS, l)?),
        W::End,
        W::End,
    ]);
    finish(class, l, c)
}

fn write_type<R: Read + Seek>(
    class: u32,
    model: &Model,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if model.type_name.is_empty() {
        return binding::fail(
            class,
            MarshalException,
            "Anonymous JAXB type cannot replace its declared type",
            l,
            c,
        );
    }
    let xsi = word(binding::XSI, l);
    let prefix = word("xsi", l);
    c.extend([W::LocalGet(2), W::Call(prefix), W::Call(xsi)]);
    call("writeNamespace", TWO, l, c)?;
    let name = if model.type_namespace.is_empty() {
        model.type_name.clone()
    } else {
        c.extend([
            W::LocalGet(2),
            W::Call(word("t", l)),
            W::Call(word(&model.type_namespace, l)),
        ]);
        call("writeNamespace", TWO, l, c)?;
        format!("t:{}", model.type_name)
    };
    c.extend([
        W::LocalGet(2),
        W::Call(prefix),
        W::Call(xsi),
        W::Call(word("type", l)),
        W::Call(word(&name, l)),
    ]);
    call(
        "writeAttribute",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        l,
        c,
    )
}

fn fields<R: Read + Seek>(class: u32, m: &Model, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    for p in &m.fields {
        let optional = p.primitive.is_none();
        if optional {
            p.access.get(m.id, 1, l, c)?;
            c.extend([W::LocalTee(9), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
        }
        if p.repeated.is_some() {
            if let Some((name, ns)) = &p.wrapper {
                indent(class, "\n    ", l, c)?;
                start(name, ns, true, l, c)?;
                // Compare the item's namespace against the wrapper's default.
                c.extend([
                    W::LocalGet(3),
                    W::LocalSet(5),
                    W::Call(word(ns, l)),
                    W::LocalSet(3),
                ]);
            }
            c.push(W::LocalGet(9));
            let iter = Builtin::Collections(C::Iterator);
            c.extend([
                W::Call(virtual_call(
                    Builtin::Collections(C::Collection),
                    "iterator",
                    "()Ljava/util/Iterator;",
                    l,
                )?),
                W::LocalSet(6),
                W::Block(EMPTY),
                W::Loop(EMPTY),
                W::LocalGet(6),
                W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(6),
                W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
                W::LocalTee(7),
                W::RefIsNull,
                W::BrIf(0),
            ]);
            write_one(class, m, p, l, c)?;
            c.extend([W::Br(0), W::End, W::End]);
            if p.wrapper.is_some() {
                c.extend([W::LocalGet(5), W::LocalSet(3), W::LocalGet(2)]);
                call("writeEndElement", "()V", l, c)?;
            }
        } else {
            write_one(class, m, p, l, c)?;
        }
        if optional {
            c.push(W::End);
        }
    }
    if m.fields.iter().any(|p| p.kind == Kind::Element) {
        indent(class, "\n", l, c)?;
    }
    Ok(())
}

// Evaluate a reference getter once, including the null check.
fn source<R: Read + Seek>(id: u32, p: &Property, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    if p.repeated.is_some() {
        c.push(W::LocalGet(7));
    } else if p.primitive.is_none() {
        c.push(W::LocalGet(9));
    } else {
        p.access.get(id, 1, l, c)?;
    }
    Ok(())
}
fn value<R: Read + Seek>(id: u32, p: &Property, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    if p.adapter.is_some() {
        c.push(W::LocalGet(7));
        Ok(())
    } else {
        source(id, p, l, c)
    }
}

fn write_one<R: Read + Seek>(
    class: u32,
    m: &Model,
    p: &Property,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if let Some(adapter) = p.adapter {
        adaptation::instance(class, adapter, 8, l, c)?;
        if p.repeated.is_some() {
            c.push(W::LocalGet(7));
        } else {
            source(m.id, p, l, c)?;
            if let Some(primitive) = p.primitive {
                c.push(W::Call(static_call(
                    class,
                    Builtin::Wrapper(primitive),
                    "valueOf",
                    &primitive.factory_descriptor(),
                    l,
                )?));
            }
        }
        adaptation::invoke("marshal", l, c)?;
        c.extend([W::LocalTee(7), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    }
    if p.wires.len() == 1 {
        write_wire(class, m, p, &p.wires[0], l, c)?;
    } else {
        // Dispatch inside the iterator loop. Grouping values by alternative
        // would change the order of heterogeneous collections.
        let mut choices = vec![];
        for wire in &p.wires {
            let target = wire
                .ty
                .strip_prefix('L')
                .and_then(|t| t.strip_suffix(';'))
                .unwrap_or(&wire.ty);
            let id = l.classes.load(target)?;
            choices.push((id, wire));
        }
        choices.sort_by_cached_key(|(id, _)| std::cmp::Reverse(l.classes.ancestors(*id).count()));
        c.push(W::Block(EMPTY));
        for (id, wire) in choices {
            value(m.id, p, l, c)?;
            l.type_test(id, c);
            c.push(W::If(EMPTY));
            write_wire(class, m, p, wire, l, c)?;
            c.extend([W::Br(1), W::End]);
        }
        binding::fail(
            class,
            MarshalException,
            "No matching XML element for property value",
            l,
            c,
        )?;
        c.push(W::End);
    }
    if p.adapter.is_some() {
        c.push(W::End);
    }
    Ok(())
}

// Local 8 holds the content ID only while writing one binary element.
// A null result asks us to keep the normal inline Base64 representation.
fn mtom<R: Read + Seek>(
    class: u32,
    id: u32,
    p: &Property,
    wire: &Wire,
    mime: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let sender = J(AttachmentMarshaller);
    let bytes = l.classes.load("[B")?;
    c.push(W::Block(EMPTY));
    field(class, 4, 0, c);
    c.extend([W::RefIsNull, W::BrIf(0)]);
    field(class, 4, 0, c);
    c.extend([
        W::Call(virtual_call(sender, "isXOPPackage", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    field(class, 4, 0, c);
    value(id, p, l, c)?;
    c.push(W::I32Const(0));
    value(id, p, l, c)?;
    c.extend([
        cast(bytes),
        W::ArrayLen,
        W::Call(word(mime, l)),
        W::Call(word(&wire.namespace, l)),
        W::Call(word(&wire.name, l)),
        W::Call(virtual_call(
            sender,
            "addMtomAttachment",
            "([BIILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(8),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(2),
        W::Call(word("xop", l)),
        W::Call(word("Include", l)),
        W::Call(word(binding::XOP, l)),
    ]);
    call(
        "writeStartElement",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        l,
        c,
    )?;
    c.extend([
        W::LocalGet(2),
        W::Call(word("xop", l)),
        W::Call(word(binding::XOP, l)),
    ]);
    call("writeNamespace", TWO, l, c)?;
    c.extend([W::LocalGet(2), W::Call(word("href", l)), W::LocalGet(8)]);
    call("writeAttribute", TWO, l, c)?;
    c.push(W::LocalGet(2));
    call("writeEndElement", "()V", l, c)?;
    c.extend([W::Br(1), W::End]);
    Ok(())
}

fn write_wire<R: Read + Seek>(
    class: u32,
    m: &Model,
    p: &Property,
    wire: &Wire,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if p.kind == Kind::Element {
        indent(class, "\n    ", l, c)?;
        start(&wire.name, &wire.namespace, true, l, c)?;
        if let Some(child) = wire.child {
            c.push(W::LocalGet(0));
            value(m.id, p, l, c)?;
            c.extend([
                W::LocalGet(2),
                W::Call(word(&wire.namespace, l)),
                W::LocalGet(4),
                W::Call(l.class_mirror(child).1),
                W::Call(virtual_call(J(WriterImpl), "writeFields", FIELDS, l)?),
                W::LocalGet(2),
            ]);
            call("writeEndElement", "()V", l, c)?;
            return Ok(());
        }
    }
    if p.kind == Kind::Element
        && wire.ty == "[B"
        && let Some(mime) = &p.mime
    {
        c.push(W::Block(EMPTY));
        mtom(class, m.id, p, wire, mime, l, c)?;
        c.push(W::LocalGet(2));
        lexical(class, m.id, p, wire, l, c)?;
        call("writeCharacters", STR, l, c)?;
        c.extend([W::End, W::LocalGet(2)]);
        return call("writeEndElement", "()V", l, c);
    }
    let attribute = p.kind == Kind::Attribute;
    let namespaced = attribute && !wire.namespace.is_empty();
    if namespaced {
        let prefix = word(&format!("ns{}", p.index + 1), l);
        c.extend([
            W::LocalGet(2),
            W::Call(prefix),
            W::Call(word(&wire.namespace, l)),
        ]);
        call("writeNamespace", TWO, l, c)?;
        c.extend([
            W::LocalGet(2),
            W::Call(prefix),
            W::Call(word(&wire.namespace, l)),
        ]);
    } else {
        c.push(W::LocalGet(2));
    }
    if attribute {
        c.push(W::Call(word(&wire.name, l)));
    }
    lexical(class, m.id, p, wire, l, c)?;
    if attribute {
        call(
            "writeAttribute",
            if namespaced {
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"
            } else {
                TWO
            },
            l,
            c,
        )?;
    } else {
        call("writeCharacters", STR, l, c)?;
        if p.kind == Kind::Element {
            c.push(W::LocalGet(2));
            call("writeEndElement", "()V", l, c)?;
        }
    }
    Ok(())
}

fn lexical<R: Read + Seek>(
    class: u32,
    id: u32,
    p: &Property,
    wire: &Wire,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = wire.ty.as_str();
    value(id, p, l, c)?;
    let print = match ty {
        "Ljava/lang/String;" => return Ok(()),
        "[B" => "printBase64Binary",
        "Ljava/math/BigInteger;" => "printInteger",
        "Ljava/math/BigDecimal;" => "printDecimal",
        "Ljava/util/Calendar;" => "printDateTime",
        "I" => "printInt",
        "S" => "printShort",
        "B" => "printByte",
        "Z" => "printBoolean",
        "J" => "printLong",
        "F" => "printFloat",
        "D" => "printDouble",
        "C" => {
            c.push(W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(C)Ljava/lang/String;",
                l,
            )?));
            return Ok(());
        }
        _ if ty
            .strip_prefix('L')
            .and_then(|s| s.strip_suffix(';'))
            .and_then(Primitive::by_wrapper)
            .is_some() =>
        {
            c.push(W::Call(virtual_call(
                Builtin::Object,
                "toString",
                STRING,
                l,
            )?));
            return Ok(());
        }
        _ => {
            c.push(W::Drop);
            return binding::fail(
                class,
                MarshalException,
                &format!("Unsupported property {}", wire.name),
                l,
                c,
            );
        }
    };
    c.push(W::Call(static_call(
        class,
        J(DatatypeConverter),
        print,
        &format!("({ty})Ljava/lang/String;"),
        l,
    )?));
    Ok(())
}

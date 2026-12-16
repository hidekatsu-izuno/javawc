//! Output factories wrap a Java Writer. The host owns only XML syntax state.
use super::*;
use crate::wasm::bytecode::writers;
use abi::output::*;
mod event;
const WRITER: Builtin = Builtin::Writer(writers::Class::Writer);
const STREAM: Builtin = Builtin::Document(XmlStreamWriter);
const FACTORY_API: Builtin = Builtin::Document(XmlOutputFactory);
const ERROR: Builtin = Builtin::Document(XmlStreamError);
const REPAIR: &str = "javax.xml.stream.isRepairingNamespaces";
type Signature = (&'static str, &'static str);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Op {
    Abstract,
    Create(bool, &'static str),
    Property(Property),
    Write(Signature),
    Add(Signature),
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor => Self;
        (XmlOutputFactory, "getProperty", GET_PROPERTY) => Self::Abstract,
        (XmlOutputFactory, "setProperty", SET_PROPERTY) => Self::Abstract,
        (XmlOutputFactory, "isPropertySupported", "(Ljava/lang/String;)Z") => Self::Abstract,
        (XmlOutputFactoryImpl, "getProperty", GET_PROPERTY) => Self::Property(Property::Get),
        (XmlOutputFactoryImpl, "setProperty", SET_PROPERTY) => Self::Property(Property::Set),
        (XmlOutputFactoryImpl, "isPropertySupported", "(Ljava/lang/String;)Z") => Self::Property(Property::Supports),
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLStreamWriter", "(Ljava/io/Writer;)Ljavax/xml/stream/XMLStreamWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(false,"(Ljava/io/Writer;)Ljavax/xml/stream/XMLStreamWriter;")},
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLStreamWriter", "(Ljava/io/OutputStream;)Ljavax/xml/stream/XMLStreamWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(false,"(Ljava/io/OutputStream;)Ljavax/xml/stream/XMLStreamWriter;")},
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLStreamWriter", "(Ljava/io/OutputStream;Ljava/lang/String;)Ljavax/xml/stream/XMLStreamWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(false,"(Ljava/io/OutputStream;Ljava/lang/String;)Ljavax/xml/stream/XMLStreamWriter;")},
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLStreamWriter", "(Ljavax/xml/transform/Result;)Ljavax/xml/stream/XMLStreamWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(false,"(Ljavax/xml/transform/Result;)Ljavax/xml/stream/XMLStreamWriter;")},
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLEventWriter", "(Ljava/io/Writer;)Ljavax/xml/stream/XMLEventWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(true,"(Ljava/io/Writer;)Ljavax/xml/stream/XMLStreamWriter;")},
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLEventWriter", "(Ljava/io/OutputStream;)Ljavax/xml/stream/XMLEventWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(true,"(Ljava/io/OutputStream;)Ljavax/xml/stream/XMLStreamWriter;")},
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLEventWriter", "(Ljava/io/OutputStream;Ljava/lang/String;)Ljavax/xml/stream/XMLEventWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(true,"(Ljava/io/OutputStream;Ljava/lang/String;)Ljavax/xml/stream/XMLStreamWriter;")},
        (XmlOutputFactory | XmlOutputFactoryImpl, "createXMLEventWriter", "(Ljavax/xml/transform/Result;)Ljavax/xml/stream/XMLEventWriter;") => if class==XmlOutputFactory {Self::Abstract} else {Self::Create(true,"(Ljavax/xml/transform/Result;)Ljavax/xml/stream/XMLStreamWriter;")},
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Create(event, desc) => {
                nonnull(1, l, c);
                let argc = l.signature(desc)?.params.len() as u32;
                if event {
                    c.extend((0..=argc).map(W::LocalGet));
                    c.extend([
                        W::Call(virtual_call(FACTORY_API, "createXMLStreamWriter", desc, l)?),
                        W::StructNew(instance(XmlEventWriterImpl, l)),
                    ]);
                } else if desc.starts_with("(Ljavax/") {
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(instance(StreamResult, l))),
                        W::I32Eqz,
                    ]);
                    streams::reject(ERROR, l, c);
                    for (getter, ty, ctor) in [
                        (
                            "getWriter",
                            "()Ljava/io/Writer;",
                            "(Ljava/io/Writer;)Ljavax/xml/stream/XMLStreamWriter;",
                        ),
                        (
                            "getOutputStream",
                            "()Ljava/io/OutputStream;",
                            "(Ljava/io/OutputStream;)Ljavax/xml/stream/XMLStreamWriter;",
                        ),
                    ] {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(
                                Builtin::Document(StreamResult),
                                getter,
                                ty,
                                l,
                            )?),
                            W::LocalTee(2),
                            W::RefIsNull,
                            W::I32Eqz,
                            W::If(BlockType::Empty),
                            W::LocalGet(0),
                            W::LocalGet(2),
                            W::Call(virtual_call(FACTORY_API, "createXMLStreamWriter", ctor, l)?),
                            W::Return,
                            W::End,
                        ]);
                    }
                    throw(ERROR, l, c);
                    return Ok(vec![PAYLOAD]);
                } else {
                    let bytes = desc.starts_with("(Ljava/io/OutputStream;");
                    if bytes {
                        let api = Builtin::Writer(writers::Class::OutputStreamWriter);
                        let ty = l.builtin_instance(api);
                        let init = l
                            .construct(
                                class,
                                &MethodRef {
                                    class: api.name().into(),
                                    name: "<init>".into(),
                                    descriptor: "(Ljava/io/OutputStream;Ljava/lang/String;)V"
                                        .into(),
                                },
                                ty,
                                ty,
                            )?
                            .expect("OutputStreamWriter constructor");
                        c.extend([
                            W::StructNewDefault(ty),
                            W::LocalTee(argc + 1),
                            W::LocalGet(1),
                            if argc == 2 {
                                W::LocalGet(2)
                            } else {
                                W::Call(concat::word("UTF-8", l))
                            },
                            W::Call(init),
                        ]);
                    }
                    field(class, 0, 0, c);
                    c.extend([
                        W::Call(l.import(Import::StaxOutput)),
                        W::LocalGet(if bytes { argc + 1 } else { 1 }),
                        NO_REF,
                    ]);
                    field(class, 0, 0, c);
                    c.push(W::StructNew(instance(XmlStreamWriterImpl, l)));
                    if bytes {
                        return Ok(vec![PAYLOAD]);
                    }
                }
            }
            Self::Property(op) => property(class, 0, op, l, c)?,
            Self::Write(sig) => return write(class, sig, l, c),
            Self::Add(sig) => return event::emit(class, sig, l, c),
        }
        Ok(vec![])
    }
}
pub(super) fn signatures(class: Class) -> impl Iterator<Item = Signature> {
    let owner = match class {
        XmlEventWriterImpl => XmlEventWriter,
        XmlStreamWriterImpl => XmlStreamWriter,
        _ => class,
    };
    Op::operation_signatures(class)
        .chain(transform::Op::operation_signatures(owner).filter(move |_| owner != class))
}
pub(super) fn find(class: Class, name: &str, desc: &str) -> Option<Op> {
    if matches!(class, XmlEventWriterImpl | XmlStreamWriterImpl) {
        let sig = signatures(class).find(|&sig| sig == (name, desc))?;
        return Some(if class == XmlEventWriterImpl {
            Op::Add(sig)
        } else {
            Op::Write(sig)
        });
    }
    Op::operation(class, name, desc)
}
fn property<R: Read + Seek>(
    class: u32,
    slot: u32,
    op: Property,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(concat::word(REPAIR, l)),
        W::LocalGet(1),
        W::Call(l.string_equals()),
    ]);
    if matches!(op, Property::Supports) {
        return Ok(());
    }
    c.push(W::I32Eqz);
    streams::reject(Builtin::IllegalArgumentException, l, c);
    if matches!(op, Property::Get) {
        field(class, slot, 0, c);
        c.push(W::Call(l.wrapper_factory(Primitive::Boolean)));
    } else {
        let boolean = Builtin::Wrapper(Primitive::Boolean);
        c.extend([
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(boolean))),
            W::I32Eqz,
        ]);
        streams::reject(Builtin::IllegalArgumentException, l, c);
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(2),
            W::Call(virtual_call(boolean, "booleanValue", "()Z", l)?),
            streams::store(class, slot),
        ]);
    }
    Ok(())
}
fn write<R: Read + Seek>(
    class: u32,
    (name, desc): Signature,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let count = l.signature(desc)?.params.len() as u32;
    let temp = count + 1;
    let (op, slots) = match (name, count) {
        ("writeStartElement" | "writeEmptyElement", n) => {
            let op = if name == "writeStartElement" {
                START
            } else {
                EMPTY
            };
            (
                op,
                match n {
                    1 => [0, 0, 1, 0],
                    2 => [0, 1, 2, 0],
                    _ => [1, 3, 2, 0],
                },
            )
        }
        ("writeAttribute", n) => (
            ATTR,
            match n {
                2 => [0, 0, 1, 2],
                3 => [0, 1, 2, 3],
                _ => [1, 2, 3, 4],
            },
        ),
        ("writeNamespace", _) => (NS, [1, 2, 0, 0]),
        ("writeDefaultNamespace", _) => (NS, [0, 1, 0, 0]),
        ("writeEndElement", _) => (END, [0; 4]),
        ("writeEndDocument", _) => (END_DOC, [0; 4]),
        ("writeStartDocument", n) => (DOC, [0, 0, n, if n == 2 { 1 } else { 0 }]),
        ("writeProcessingInstruction", n) => (PI, [0, 0, 1, if n == 2 { 2 } else { 0 }]),
        ("writeCharacters", n) => {
            if n == 3 {
                let convert = crate::wasm::bytecode::instant::static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "([CII)Ljava/lang/String;",
                    l,
                )?;
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(convert),
                    W::LocalSet(temp),
                ]);
            }
            (TEXT, [0, 0, 0, if n == 3 { temp } else { 1 }])
        }
        ("writeDTD", _) => (RAW, [0, 0, 0, 1]),
        ("writeComment", _) => (COMMENT, [0, 0, 0, 1]),
        ("writeCData", _) => (CDATA, [0, 0, 0, 1]),
        ("writeEntityRef", _) => (ENTITY, [0, 0, 0, 1]),
        ("setPrefix", _) => (BIND, [1, 2, 0, 0]),
        ("setDefaultNamespace", _) => (BIND, [0, 1, 0, 0]),
        ("getPrefix", _) => (PREFIX, [0, 1, 0, 0]),
        _ => {
            match name {
                "flush" | "close" => {
                    field(class, 1, 0, c);
                    c.push(W::Call(virtual_call(WRITER, "flush", "()V", l)?));
                }
                "getNamespaceContext" => field(class, 2, 0, c),
                "setNamespaceContext" => c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    streams::store(class, 2),
                ]),
                "getProperty" => property(class, 3, Property::Get, l, c)?,
                _ => unreachable!(),
            }
            return Ok(vec![]);
        }
    };
    field(class, 0, 0, c);
    c.extend([W::RefAsNonNull, W::I32Const(op)]);
    for slot in slots {
        if slot == 0 {
            c.push(W::RefNull(ARRAY_HEAP));
        } else {
            transform::chars(slot, true, l, c)?;
        }
    }
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load("[C")?),
        W::Call(l.import(Import::StaxWrite)),
        W::LocalTee(temp),
        W::RefIsNull,
    ]);
    if op == PREFIX {
        c.extend([
            W::If(BlockType::Result(PAYLOAD)),
            NO_REF,
            W::Else,
            W::LocalGet(temp),
            W::StructNew(l.runtime_string()),
            W::End,
        ]);
    } else {
        streams::reject(ERROR, l, c);
        if op != BIND {
            field(class, 1, 0, c);
            c.extend([
                W::LocalGet(temp),
                cast(l.classes.load("[C")?),
                W::Call(virtual_call(WRITER, "write", "([C)V", l)?),
            ]);
        }
    }
    Ok(vec![PAYLOAD])
}

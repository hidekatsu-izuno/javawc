//! SAX adapters for JAXB. Read the live object at parse time, and bind
//! incoming events only after their complete document has arrived.
use super::*;
use crate::wasm::bytecode::{
    collections, concat::word, documents::Class as D, instant::static_call,
};
const HANDLER: &str = "()Ljakarta/xml/bind/UnmarshallerHandler;";
const RESULT: &str = "()Ljava/lang/Object;";
const PARSE: &str = "(Lorg/xml/sax/InputSource;)V";
const STRING: &str = "(Ljava/lang/String;)V";
const WRITER: Builtin = Builtin::Document(D::XmlStreamWriter);
const EMPTY: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (JAXBSource,"<init>","(Ljakarta/xml/bind/JAXBContext;Ljava/lang/Object;)V"|"(Ljakarta/xml/bind/Marshaller;Ljava/lang/Object;)V")=>Op::Util,
    (JAXBResult,"<init>","(Ljakarta/xml/bind/JAXBContext;)V"|"(Ljakarta/xml/bind/Unmarshaller;)V")=>Op::Util,
    (Unmarshaller,"getUnmarshallerHandler",HANDLER)=>Op::Abstract,
    (ReaderImpl,"getUnmarshallerHandler",HANDLER)=>Op::Util,
    (UnmarshallerHandler,"getResult",RESULT)=>Op::Abstract,
    (JAXBResult|JaxbResultHandler,"getResult",RESULT)=>Op::Util,
    (JaxbSourceReader,"parse",PARSE|STRING)=>Op::Util,
    (JaxbResultHandler,"startDocument"|"endDocument","()V")=>Op::Util,
    (JaxbResultHandler,"startElement","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Lorg/xml/sax/Attributes;)V")=>Op::Util,
    (JaxbResultHandler,"endElement","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V")=>Op::Util,
    (JaxbResultHandler,"characters"|"ignorableWhitespace","([CII)V")=>Op::Util,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let kind = l.classes.builtin(class);
    match m.name.as_str() {
        "<init>" => {
            let source = kind == Some(J(JAXBSource));
            for index in 1..=if source { 2 } else { 1 } {
                c.extend([W::LocalGet(index), W::RefIsNull, W::If(EMPTY)]);
                binding::fail(class, JAXBException, "Null JAXB adapter argument", l, c)?;
                c.push(W::End);
            }
            if m.descriptor.starts_with("(Ljakarta/xml/bind/JAXBContext;") {
                let (method, desc) = if source {
                    ("createMarshaller", "()Ljakarta/xml/bind/Marshaller;")
                } else {
                    ("createUnmarshaller", "()Ljakarta/xml/bind/Unmarshaller;")
                };
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(J(JAXBContext), method, desc, l)?),
                    W::LocalSet(1),
                ]);
            }
            c.extend([W::LocalGet(0), cast(class)]);
            if source {
                // The XML filter owns the handler registrations and forwards
                // events from the runtime's namespace-aware SAX parser.
                c.extend((0..4).map(|_| W::RefNull(NULL_REF)));
                c.extend([
                    W::Call(static_call(
                        class,
                        Builtin::Document(D::SaxXmlReaderFactory),
                        "createXMLReader",
                        "()Lorg/xml/sax/XMLReader;",
                        l,
                    )?),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::StructNew(l.builtin_instance(J(JaxbSourceReader))),
                    set(class, 0),
                    W::LocalGet(0),
                    cast(class),
                    W::StructNewDefault(l.builtin_instance(Builtin::Document(D::InputSource))),
                    set(class, 1),
                ]);
            } else {
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        J(Unmarshaller),
                        "getUnmarshallerHandler",
                        HANDLER,
                        l,
                    )?),
                    W::LocalTee(1),
                    set(class, 0),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, 3),
                ]);
            }
        }
        "getUnmarshallerHandler" => c.extend([
            W::LocalGet(0),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::StructNew(l.builtin_instance(J(JaxbResultHandler))),
        ]),
        "getResult" => {
            field(class, 3, 0, c);
            if kind == Some(J(JAXBResult)) {
                c.push(W::Call(virtual_call(
                    J(UnmarshallerHandler),
                    "getResult",
                    RESULT,
                    l,
                )?));
            } else {
                c.extend([W::RefIsNull, W::If(EMPTY)]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::IllegalStateException),
                ));
                c.push(W::End);
                field(class, 3, 0, c);
            }
        }
        "parse" => {
            writer(class, 2, l, c)?;
            field(class, 5, 0, c);
            field(class, 6, 0, c);
            c.extend([
                W::LocalGet(2),
                W::Call(virtual_call(
                    J(Marshaller),
                    "marshal",
                    "(Ljava/lang/Object;Ljava/io/Writer;)V",
                    l,
                )?),
            ]);
            reader(class, 2, 3, l, c)?;
            let (input, init) = collections::constructor(
                class,
                Builtin::Document(D::InputSource),
                "(Ljava/io/Reader;)V",
                l,
            )?;
            c.extend([
                W::StructNewDefault(input),
                W::LocalTee(1),
                W::LocalGet(3),
                W::Call(init),
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(
                    l.special_call(
                        class,
                        &MethodRef {
                            class: Builtin::Document(D::SaxFilterImpl).name().into(),
                            name: "parse".into(),
                            descriptor: PARSE.into(),
                        },
                        false,
                    )?
                    .0,
                ),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        "startDocument" => {
            writer(class, 1, l, c)?;
            let factory = Builtin::Document(D::XmlOutputFactory);
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::RefNull(NULL_REF),
                set(class, 3),
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                set(class, 1),
                W::LocalGet(0),
                cast(class),
                W::Call(static_call(
                    class,
                    factory,
                    "newFactory",
                    "()Ljavax/xml/stream/XMLOutputFactory;",
                    l,
                )?),
                W::LocalGet(1),
                W::Call(virtual_call(
                    factory,
                    "createXMLStreamWriter",
                    "(Ljava/io/Writer;)Ljavax/xml/stream/XMLStreamWriter;",
                    l,
                )?),
                set(class, 2),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "startElement" => return start_element(class, l, c),
        "endElement" => {
            field(class, 2, 0, c);
            c.push(W::Call(virtual_call(WRITER, "writeEndElement", "()V", l)?));
        }
        "characters" | "ignorableWhitespace" => {
            field(class, 2, 0, c);
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(virtual_call(WRITER, "writeCharacters", "([CII)V", l)?),
            ]);
        }
        "endDocument" => {
            field(class, 2, 0, c);
            c.push(W::Call(virtual_call(WRITER, "flush", "()V", l)?));
            field(class, 1, 0, c);
            c.push(W::LocalSet(1));
            reader(class, 1, 2, l, c)?;
            c.extend([W::LocalGet(0), cast(class)]);
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(2),
                W::Call(virtual_call(
                    J(Unmarshaller),
                    "unmarshal",
                    "(Ljava/io/Reader;)Ljava/lang/Object;",
                    l,
                )?),
                set(class, 3),
            ]);
            for slot in [1, 2] {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::RefNull(NULL_REF),
                    set(class, slot),
                ]);
            }
            return Ok(vec![PAYLOAD; 2]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
fn writer<R: Read + Seek>(class: u32, slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let (writer, init) =
        collections::constructor(class, Builtin::Document(D::StringWriter), "()V", l)?;
    c.extend([
        W::StructNewDefault(writer),
        W::LocalTee(slot),
        W::Call(init),
    ]);
    Ok(())
}
fn reader<R: Read + Seek>(
    class: u32,
    writer: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (reader, init) = collections::constructor(
        class,
        Builtin::Document(D::StringReader),
        "(Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        W::StructNewDefault(reader),
        W::LocalTee(slot),
        W::LocalGet(writer),
        W::Call(l.object_to_string()?),
        W::Call(init),
    ]);
    Ok(())
}
fn start_element<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // Rebasing element namespaces on the default binding avoids depending on
    // SAX's optional qualified names. Give namespaced attributes distinct prefixes.
    let attrs = Builtin::Document(D::SaxAttributes);
    let indexed = "(I)Ljava/lang/String;";
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", l)?;
    field(class, 2, 0, c);
    c.extend([
        W::LocalGet(2),
        W::Call(empty),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(3),
        W::Else,
        W::LocalGet(2),
        W::End,
        W::Call(virtual_call(WRITER, "writeStartElement", STRING, l)?),
    ]);
    field(class, 2, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(WRITER, "writeDefaultNamespace", STRING, l)?),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(5),
        W::LocalGet(4),
        W::Call(virtual_call(attrs, "getLength", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
    ]);
    for (method, slot) in [("getURI", 6), ("getLocalName", 7), ("getValue", 8)] {
        c.extend([
            W::LocalGet(4),
            W::LocalGet(5),
            W::Call(virtual_call(attrs, method, indexed, l)?),
            W::LocalSet(slot),
        ]);
    }
    c.extend([
        W::LocalGet(7),
        W::Call(empty),
        W::If(EMPTY),
        W::LocalGet(4),
        W::LocalGet(5),
        W::Call(virtual_call(attrs, "getQName", indexed, l)?),
        W::LocalSet(7),
        W::End,
        W::LocalGet(6),
        W::Call(empty),
        W::If(EMPTY),
    ]);
    field(class, 2, 0, c);
    let two = "(Ljava/lang/String;Ljava/lang/String;)V";
    c.extend([
        W::LocalGet(7),
        W::LocalGet(8),
        W::Call(virtual_call(WRITER, "writeAttribute", two, l)?),
        W::Else,
        W::Call(word("ns", l)),
        W::LocalGet(5),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(9),
    ]);
    field(class, 2, 0, c);
    c.extend([
        W::LocalGet(9),
        W::LocalGet(6),
        W::Call(virtual_call(WRITER, "writeNamespace", two, l)?),
    ]);
    field(class, 2, 0, c);
    c.extend([
        W::LocalGet(9),
        W::LocalGet(6),
        W::LocalGet(7),
        W::LocalGet(8),
        W::Call(virtual_call(
            WRITER,
            "writeAttribute",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            l,
        )?),
        W::End,
        W::LocalGet(5),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(5),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD])
}

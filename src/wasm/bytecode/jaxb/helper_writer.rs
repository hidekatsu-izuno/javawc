//! AbstractMarshallerImpl adapts destinations to the application's Result
//! overload. Properties call protected hooks so subclasses retain control.
use super::adaptation::{GET_KEY, SET_KEY, SET_ONE};
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections,
    concat::word,
    documents::{Class as D, virtual_call_from},
    filesystem::path::Cleanup,
    instant::static_call,
};
const OWNER: Builtin = J(AbstractMarshallerImpl);
const EMPTY: BlockType = BlockType::Empty;
const OUT: &str = "(Ljava/lang/Object;Ljava/io/OutputStream;)V";
const FILE: &str = "(Ljava/lang/Object;Ljava/io/File;)V";
const WRITER: &str = "(Ljava/lang/Object;Ljava/io/Writer;)V";
const SAX: &str = "(Ljava/lang/Object;Lorg/xml/sax/ContentHandler;)V";
const DOM: &str = "(Ljava/lang/Object;Lorg/w3c/dom/Node;)V";
const RESULT: &str = "(Ljava/lang/Object;Ljavax/xml/transform/Result;)V";
const GET_TEXT: &str = "()Ljava/lang/String;";
const PUT_TEXT: &str = "(Ljava/lang/String;)V";
use crate::wasm::bytecode::Code;

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (AbstractMarshallerImpl,"<init>","()V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"marshal",OUT|WRITER|SAX|DOM|FILE|"(Ljava/lang/Object;Ljavax/xml/stream/XMLEventWriter;)V"|"(Ljava/lang/Object;Ljavax/xml/stream/XMLStreamWriter;)V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getNode","(Ljava/lang/Object;)Lorg/w3c/dom/Node;")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getEncoding"|"getSchemaLocation"|"getNoNSSchemaLocation",GET_TEXT)=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setEncoding"|"setSchemaLocation"|"setNoNSSchemaLocation",PUT_TEXT)=>Op::HelperWriter,
    (AbstractMarshallerImpl,"isFormattedOutput"|"isFragment","()Z")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setFormattedOutput"|"setFragment","(Z)V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getJavaEncoding","(Ljava/lang/String;)Ljava/lang/String;")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getProperty","(Ljava/lang/String;)Ljava/lang/Object;")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setProperty","(Ljava/lang/String;Ljava/lang/Object;)V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getEventHandler","()Ljakarta/xml/bind/ValidationEventHandler;")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setEventHandler","(Ljakarta/xml/bind/ValidationEventHandler;)V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getSchema","()Ljavax/xml/validation/Schema;")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setSchema","(Ljavax/xml/validation/Schema;)V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setAdapter",SET_ONE|SET_KEY)=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getAdapter",GET_KEY)=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setAttachmentMarshaller","(Ljakarta/xml/bind/attachment/AttachmentMarshaller;)V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getAttachmentMarshaller","()Ljakarta/xml/bind/attachment/AttachmentMarshaller;")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"setListener","(Ljakarta/xml/bind/Marshaller$Listener;)V")=>Op::HelperWriter,
    (AbstractMarshallerImpl,"getListener","()Ljakarta/xml/bind/Marshaller$Listener;")=>Op::HelperWriter,
}

const PROPERTIES: [(&str, &str, &str); 5] = [
    ("jaxb.encoding", "getEncoding", "setEncoding"),
    (
        "jaxb.schemaLocation",
        "getSchemaLocation",
        "setSchemaLocation",
    ),
    (
        "jaxb.noNamespaceSchemaLocation",
        "getNoNSSchemaLocation",
        "setNoNSSchemaLocation",
    ),
    (
        "jaxb.formatted.output",
        "isFormattedOutput",
        "setFormattedOutput",
    ),
    ("jaxb.fragment", "isFragment", "setFragment"),
];

pub(super) fn flags(name: &str, descriptor: &str) -> u16 {
    if matches!(name, "<init>" | "getJavaEncoding")
        || PROPERTIES.iter().any(|&(_, g, s)| name == g || name == s)
    {
        PROTECTED
    } else if name == "marshal" && matches!(descriptor, OUT | WRITER | SAX | DOM) {
        PUBLIC | FINAL
    } else {
        PUBLIC
    }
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
        "<init>" | "setEventHandler" => {
            let init = name == "<init>";
            if init {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::Call(word("UTF-8", l)),
                    set(class, 1),
                ]);
            }
            c.extend([W::LocalGet(0), cast(class)]);
            if !init {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
            }
            let (ty, ctor) =
                collections::constructor(class, J(DefaultValidationEventHandler), "()V", l)?;
            let slot = if init { 1 } else { 2 };
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(slot),
                W::Call(ctor),
                W::LocalGet(slot),
            ]);
            if !init {
                c.extend([W::Else, W::LocalGet(1), W::End]);
            }
            c.push(set(class, 0));
            return Ok(vec![PAYLOAD]);
        }
        "getEventHandler" => field(class, 0, 0, c),
        "marshal" if matches!(desc, OUT | WRITER | FILE | SAX | DOM) => {
            return marshal(class, desc, l, c);
        }
        "setAdapter" if desc == SET_ONE => {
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
                W::Call(virtual_call(OWNER, "setAdapter", SET_KEY, l)?),
            ]);
        }
        "getProperty" | "setProperty" => property(class, name == "setProperty", l, c)?,
        "getJavaEncoding" => {
            java_encoding(l, c)?;
            return Ok(vec![PAYLOAD]);
        }
        _ => {
            for (index, (_, get, put)) in PROPERTIES.iter().enumerate() {
                let slot = index as u32 + 1;
                if name == *get {
                    field(class, slot, 0, c);
                    return Ok(vec![]);
                }
                if name == *put {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(1),
                        set(class, slot),
                    ]);
                    return Ok(vec![]);
                }
            }
            if name == "getNode" {
                nonnull_with(1, Builtin::IllegalArgumentException, l, c);
            }
            c.extend(exceptions::throw_new(
                l.exception(Builtin::UnsupportedOperationException),
            ));
        }
    }
    Ok(vec![])
}

fn property<R: Read + Seek>(
    class: u32,
    write: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    nonnull_with(1, Builtin::IllegalArgumentException, l, c);
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    for (key, get, put) in PROPERTIES {
        let flag = get.starts_with("is");
        c.extend([
            W::LocalGet(1),
            W::Call(word(key, l)),
            W::Call(l.string_equals()),
            W::If(EMPTY),
        ]);
        if write {
            let ty = l
                .classes
                .load_builtin(if flag { boolean } else { Builtin::String });
            c.push(W::LocalGet(2));
            l.type_test(ty, c);
            c.extend([W::I32Eqz, W::If(EMPTY)]);
            binding::fail(class, PropertyException, key, l, c)?;
            c.extend([W::End, W::LocalGet(0), W::LocalGet(2)]);
            if flag {
                c.push(W::Call(virtual_call(boolean, "booleanValue", "()Z", l)?));
            }
            c.push(W::Call(virtual_call_from(
                class,
                OWNER,
                put,
                if flag { "(Z)V" } else { PUT_TEXT },
                l,
            )?));
        } else {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call_from(
                    class,
                    OWNER,
                    get,
                    if flag { "()Z" } else { GET_TEXT },
                    l,
                )?),
            ]);
            if flag {
                c.push(W::Call(static_call(
                    class,
                    boolean,
                    "valueOf",
                    "(Z)Ljava/lang/Boolean;",
                    l,
                )?));
            }
        }
        c.extend([W::Return, W::End]);
    }
    let desc = if write {
        "(Ljava/lang/String;Ljava/lang/Object;)V"
    } else {
        PUT_TEXT
    };
    let (ty, ctor) = collections::constructor(class, J(PropertyException), desc, l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(0), W::LocalGet(1)]);
    if write {
        c.push(W::LocalGet(2));
    }
    c.extend([W::Call(ctor), W::LocalGet(0), W::Throw(exceptions::TAG)]);
    Ok(())
}

fn marshal<R: Read + Seek>(
    class: u32,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    for slot in [1, 2] {
        nonnull_with(slot, Builtin::IllegalArgumentException, l, c);
    }
    let (kind, init) = match desc {
        SAX => (D::SaxResult, "(Lorg/xml/sax/ContentHandler;)V"),
        DOM => (D::DomResult, "(Lorg/w3c/dom/Node;)V"),
        WRITER => (D::StreamResult, "(Ljava/io/Writer;)V"),
        _ => (D::StreamResult, "(Ljava/io/OutputStream;)V"),
    };
    let cleanup = if desc == FILE {
        exceptions::open_catch(c);
        let (stream, ctor) = collections::constructor(
            class,
            Builtin::by_name("java/io/FileOutputStream").unwrap(),
            "(Ljava/io/File;)V",
            l,
        )?;
        let (buffer, wrap) =
            collections::constructor(class, Builtin::BufferedOutputStream, init, l)?;
        c.extend([
            W::StructNewDefault(stream),
            W::LocalTee(3),
            W::LocalGet(2),
            W::Call(ctor),
            W::StructNewDefault(buffer),
            W::LocalTee(2),
            W::LocalGet(3),
            W::Call(wrap),
        ]);
        let cleanup = Cleanup::new(2, 4, 5, Builtin::OutputStream, l)?;
        Cleanup::begin(c);
        Some(cleanup)
    } else {
        None
    };
    let (result, ctor) = collections::constructor(class, Builtin::Document(kind), init, l)?;
    c.extend([
        W::StructNewDefault(result),
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(ctor),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(3),
        W::Call(virtual_call(J(Marshaller), "marshal", RESULT, l)?),
    ]);
    if let Some(cleanup) = cleanup {
        cleanup.end(c);
        c.push(W::Return);
        exceptions::close_catch(c);
        c.push(W::LocalTee(4));
        let io = l.classes.load_builtin(Builtin::IOException);
        l.type_test(io, c);
        let (err, ctor) =
            collections::constructor(class, J(JAXBException), "(Ljava/lang/Throwable;)V", l)?;
        c.extend([
            W::If(EMPTY),
            W::StructNewDefault(err),
            W::LocalTee(3),
            W::LocalGet(4),
            W::Call(ctor),
            W::LocalGet(3),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(4),
            W::Throw(exceptions::TAG),
        ]);
        return Ok(vec![PAYLOAD; 3]);
    }
    Ok(vec![PAYLOAD])
}

// The helper preserves a spelling the VM already accepts. Only consult
// fallback aliases for the specific unsupported-encoding exception.
fn java_encoding<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let encode = virtual_call(Builtin::String, "getBytes", "(Ljava/lang/String;)[B", l)?;
    exceptions::open_catch(c);
    c.extend([
        W::Call(word("1", l)),
        W::LocalGet(1),
        W::Call(encode),
        W::Drop,
        W::LocalGet(1),
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(2));
    let unsupported = l.classes.load("java/io/UnsupportedEncodingException")?;
    l.type_test(unsupported, c);
    c.push(W::If(EMPTY));
    for (name, alias) in [
        ("UTF-8", "UTF8"),
        ("UTF-16", "Unicode"),
        ("UTF-16BE", "UnicodeBigUnmarked"),
        ("UTF-16LE", "UnicodeLittleUnmarked"),
        ("US-ASCII", "ASCII"),
        ("TIS-620", "TIS620"),
        ("ISO-10646-UCS-2", "Unicode"),
        ("EBCDIC-CP-US", "cp037"),
        ("EBCDIC-CP-CA", "cp037"),
        ("EBCDIC-CP-NL", "cp037"),
        ("EBCDIC-CP-WT", "cp037"),
        ("EBCDIC-CP-DK", "cp277"),
        ("EBCDIC-CP-NO", "cp277"),
        ("EBCDIC-CP-FI", "cp278"),
        ("EBCDIC-CP-SE", "cp278"),
        ("EBCDIC-CP-IT", "cp280"),
        ("EBCDIC-CP-ES", "cp284"),
        ("EBCDIC-CP-GB", "cp285"),
        ("EBCDIC-CP-FR", "cp297"),
        ("EBCDIC-CP-AR1", "cp420"),
        ("EBCDIC-CP-HE", "cp424"),
        ("EBCDIC-CP-BE", "cp500"),
        ("EBCDIC-CP-CH", "cp500"),
        ("EBCDIC-CP-ROECE", "cp870"),
        ("EBCDIC-CP-YU", "cp870"),
        ("EBCDIC-CP-IS", "cp871"),
        ("EBCDIC-CP-AR2", "cp918"),
    ] {
        let alias = word(alias, l);
        c.extend([
            W::LocalGet(1),
            W::Call(word(name, l)),
            W::Call(l.string_equals()),
            W::If(EMPTY),
            W::Call(word("1", l)),
            W::Call(alias),
            W::Call(encode),
            W::Drop,
            W::Call(alias),
            W::Return,
            W::End,
        ]);
    }
    c.extend([W::End, W::LocalGet(2), W::Throw(exceptions::TAG)]);
    Ok(())
}

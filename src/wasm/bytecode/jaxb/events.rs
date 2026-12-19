//! JAXB validation callbacks, event snapshots and source positions.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    concat::word,
    documents::{Class as D, nonnull},
    instant::static_call,
    text,
};

const EVENT: &str = "(ILjava/lang/String;Ljakarta/xml/bind/ValidationEventLocator;)V";
const CAUSE: &str =
    "(ILjava/lang/String;Ljakarta/xml/bind/ValidationEventLocator;Ljava/lang/Throwable;)V";
const LOC: &str = "()Ljakarta/xml/bind/ValidationEventLocator;";
const SAX: &str = "(Lorg/xml/sax/Locator;)V";
const PARSE: &str = "(Lorg/xml/sax/SAXParseException;)V";
const NODE: &str = "(Lorg/w3c/dom/Node;)V";
const GET_NODE: &str = "()Lorg/w3c/dom/Node;";
const URL: &str = "()Ljava/net/URL;";

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (ValidationEventImpl | NotIdentifiableEventImpl | ParseConversionEventImpl | PrintConversionEventImpl,"<init>",EVENT | CAUSE)=>Op::Event,
    (ValidationEventImpl,"getSeverity","()I")=>Op::Get(0),
    (ValidationEventImpl,"setSeverity","(I)V")=>Op::Event,
    (ValidationEventImpl,"getMessage",STRING)=>Op::Get(1),
    (ValidationEventImpl,"setMessage","(Ljava/lang/String;)V")=>Op::Set(1),
    (ValidationEventImpl,"getLinkedException","()Ljava/lang/Throwable;")=>Op::Get(2),
    (ValidationEventImpl,"setLinkedException","(Ljava/lang/Throwable;)V")=>Op::Set(2),
    (ValidationEventImpl,"getLocator",LOC)=>Op::Get(3),
    (ValidationEventImpl,"setLocator","(Ljakarta/xml/bind/ValidationEventLocator;)V")=>Op::Set(3),
    (ValidationEventImpl | ValidationEventLocatorImpl,"toString",STRING)=>Op::Event,
    (ValidationEventLocatorImpl,"<init>","()V"|SAX|PARSE|NODE|VALUE)=>Op::Event,
    (ValidationEventLocatorImpl,"getURL",URL)=>Op::Get(0),
    (ValidationEventLocatorImpl,"setURL","(Ljava/net/URL;)V")=>Op::Set(0),
    (ValidationEventLocatorImpl,"getOffset","()I")=>Op::Get(1),
    (ValidationEventLocatorImpl,"setOffset","(I)V")=>Op::Set(1),
    (ValidationEventLocatorImpl,"getLineNumber","()I")=>Op::Get(2),
    (ValidationEventLocatorImpl,"setLineNumber","(I)V")=>Op::Set(2),
    (ValidationEventLocatorImpl,"getColumnNumber","()I")=>Op::Get(3),
    (ValidationEventLocatorImpl,"setColumnNumber","(I)V")=>Op::Set(3),
    (ValidationEventLocatorImpl,"getObject",OBJ)=>Op::Get(4),
    (ValidationEventLocatorImpl,"setObject",VALUE)=>Op::Set(4),
    (ValidationEventLocatorImpl,"getNode",GET_NODE)=>Op::Get(5),
    (ValidationEventLocatorImpl,"setNode",NODE)=>Op::Set(5),
    (ValidationEventCollector,"<init>"|"reset","()V")=>Op::Event,
    (ValidationEventCollector,"hasEvents","()Z")=>Op::Event,
    (ValidationEventCollector,"getEvents","()[Ljakarta/xml/bind/ValidationEvent;")=>Op::Event,
    (ValidationEventCollector,"handleEvent","(Ljakarta/xml/bind/ValidationEvent;)Z")=>Op::Event,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Some(J(ty)) = l.classes.builtin(class) else {
        unreachable!()
    };
    let name = method.name.as_str();
    let desc = method.descriptor.as_str();
    if ty == ValidationEventCollector {
        return collect(class, name, l, c);
    }
    if name == "toString" {
        return describe(class, ty, l, c);
    }
    if ty == ValidationEventLocatorImpl {
        return locator(class, desc, l, c);
    }
    if name == "setSeverity" {
        c.extend([
            W::LocalGet(1),
            W::I32Const(2),
            W::I32GtU,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            W::Call(word("Illegal severity", l)),
            c,
        );
        c.extend([
            W::End,
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            set(class, 0),
        ]);
    } else {
        // The API invokes the overridable setter from the constructor.
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                J(ValidationEventImpl),
                "setSeverity",
                "(I)V",
                l,
            )?),
        ]);
        for (i, value) in [
            (1, W::LocalGet(2)),
            (3, W::LocalGet(3)),
            (
                2,
                if desc == CAUSE {
                    W::LocalGet(4)
                } else {
                    W::RefNull(NULL_REF)
                },
            ),
        ] {
            c.extend([W::LocalGet(0), cast(class), value, set(class, i)]);
        }
    }
    Ok(vec![])
}

fn locator<R: Read + Seek>(
    class: u32,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    for i in 1..=3 {
        c.extend([W::LocalGet(0), cast(class), W::I32Const(-1), set(class, i)]);
    }
    let param = match desc {
        "()V" => return Ok(vec![]),
        SAX => "loc",
        PARSE => "e",
        NODE => "_node",
        VALUE => "_object",
        _ => unreachable!(),
    };
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word(&format!("{param} parameter must not be null"), l)),
        c,
    );
    c.push(W::End);
    if matches!(desc, NODE | VALUE) {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            set(class, if desc == NODE { 5 } else { 4 }),
        ]);
        return Ok(vec![]);
    }
    let source = Builtin::Document(if desc == SAX {
        D::SaxLocator
    } else {
        D::SaxParsingError
    });
    let (url, init) = collections::constructor(class, Builtin::Url, "(Ljava/lang/String;)V", l)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(source, "getSystemId", STRING, l)?),
        W::LocalTee(2),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::BrIf(0),
    ]);
    // A relative or malformed system id leaves the URL absent.
    exceptions::open_catch(c);
    c.extend([
        W::StructNewDefault(url),
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(init),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(3),
        set(class, 0),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(3));
    let malformed = l.exception(Builtin::MalformedURLException);
    l.type_test(malformed, c);
    c.extend([
        W::BrIf(0),
        W::LocalGet(3),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    for (i, method) in [(3, "getColumnNumber"), (2, "getLineNumber")] {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            W::Call(virtual_call(source, method, "()I", l)?),
            set(class, i),
        ]);
    }
    Ok(vec![PAYLOAD; 2])
}

fn collect<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name == "<init>" {
        let (list, init) =
            collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
        c.extend([
            W::StructNewDefault(list),
            W::LocalTee(1),
            W::Call(init),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            set(class, 0),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let list = Builtin::Collections(C::List);
    field(class, 0, 0, c);
    match name {
        "reset" => c.push(W::Call(virtual_call(list, "clear", "()V", l)?)),
        "getEvents" => c.extend([
            W::I32Const(0),
            W::ArrayNewDefault(l.classes.load("[Ljakarta/xml/bind/ValidationEvent;")?),
            W::Call(virtual_call(
                list,
                "toArray",
                "([Ljava/lang/Object;)[Ljava/lang/Object;",
                l,
            )?),
        ]),
        "hasEvents" => c.extend([W::Call(virtual_call(list, "isEmpty", "()Z", l)?), W::I32Eqz]),
        "handleEvent" => {
            // Recording happens even when a handler subsequently rejects the event.
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(list, "add", "(Ljava/lang/Object;)Z", l)?),
                W::Drop,
            ]);
            nonnull(1, l, c);
            let severity = virtual_call(J(ValidationEvent), "getSeverity", "()I", l)?;
            c.extend([
                W::LocalGet(1),
                W::Call(severity),
                W::LocalTee(2),
                W::I32Const(2),
                W::I32GtU,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_detail(
                l.exception(Builtin::InternalError),
                [
                    W::Call(word("Unrecognized event severity field \"", l)),
                    W::LocalGet(1),
                    W::Call(severity),
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(word("\"", l)),
                    W::Call(l.concatenate_strings(3)),
                ],
                c,
            );
            c.extend([W::End, W::LocalGet(2), W::I32Const(2), W::I32Ne]);
            return Ok(vec![ValType::I32]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn describe<R: Read + Seek>(
    class: u32,
    ty: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let number = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        l,
    )?;
    let event = ty == ValidationEventImpl;
    if event {
        let severity = virtual_call(J(ty), "getSeverity", "()I", l)?;
        c.extend([
            W::Call(word("[severity={0},message={1},locator={2}]", l)),
            W::LocalGet(0),
            W::Call(severity),
            W::LocalSet(1),
        ]);
        for (i, label) in ["WARNING", "ERROR", "FATAL_ERROR"].into_iter().enumerate() {
            c.extend([
                W::LocalGet(1),
                W::I32Const(i as i32),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word(label, l)),
                W::Else,
            ]);
        }
        c.extend([
            W::LocalGet(0),
            W::Call(severity),
            W::Call(number),
            W::End,
            W::End,
            W::End,
        ]);
        for (name, desc) in [("getMessage", STRING), ("getLocator", LOC)] {
            c.extend([W::LocalGet(0), W::Call(virtual_call(J(ty), name, desc, l)?)]);
        }
    } else {
        c.push(W::Call(word(
            "[node={0},object={1},url={2},line={3},col={4},offset={5}]",
            l,
        )));
        for (name, desc) in [
            ("getNode", GET_NODE),
            ("getObject", OBJ),
            ("getURL", URL),
            ("getLineNumber", "()I"),
            ("getColumnNumber", "()I"),
            ("getOffset", "()I"),
        ] {
            c.extend([W::LocalGet(0), W::Call(virtual_call(J(ty), name, desc, l)?)]);
            if desc == "()I" {
                c.push(W::Call(number));
            }
        }
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: if event { 3 } else { 6 },
        },
        W::Call(static_call(
            class,
            Builtin::Text(text::Class::MessageFormat),
            "format",
            "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
    ]);
    Ok(if event { vec![ValType::I32] } else { vec![] })
}

//! SAX ValidatorHandler, sharing the input event sink with SAXSource.
use super::*;
const OUTPUT: u32 = 7;
const PROVIDER: u32 = 8;
const SINK: u32 = 10;
const LOCATOR: u32 = 11;
pub(super) const GRAMMAR: u32 = 12;
const FRAME: u32 = 6;
const LENGTH: u32 = 7;
const INDEX: u32 = 10;
const ATTRS: u32 = 14;
const ACTIVE: u32 = 15;

fn call<R: Read + Seek>(
    class: u32,
    slot: u32,
    name: &str,
    desc: &str,
    count: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, slot, 0, c);
    c.extend((1..=count).map(W::LocalGet));
    c.push(W::Call(virtual_call(
        Builtin::Document(SaxContentHandler),
        name,
        desc,
        l,
    )?));
    Ok(())
}

pub(super) fn forward<R: Read + Seek>(
    class: u32,
    name: &str,
    desc: &str,
    count: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(name, "startDocument" | "endDocument") {
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::RefNull(RefType::EXTERNREF.heap_type),
            store(class, GRAMMAR),
        ]);
    }
    match name {
        "setDocumentLocator" => c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            store(class, LOCATOR),
        ]),
        "startDocument" => {
            reader::start(1, true, l, c);
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                store(class, SINK),
                W::LocalGet(1),
                cast(instance(SchemaEventSink, l)),
            ]);
            field(class, LOCATOR, 0, c);
            c.push(store(instance(SchemaEventSink, l), 1));
        }
        "endDocument" => {
            for slot in [SINK, LOCATOR] {
                c.extend([W::LocalGet(0), cast(class), NONE, store(class, slot)]);
            }
        }
        "startPrefixMapping" | "characters" | "ignorableWhitespace" => {
            field(class, SINK, 0, c);
            c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
            call(class, SINK, name, desc, count, l, c)?;
            c.push(W::End);
        }
        _ => {}
    }
    field(class, OUTPUT, 0, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
    call(class, OUTPUT, name, desc, count, l, c)?;
    Ok(if name == "startDocument" {
        vec![PAYLOAD]
    } else {
        vec![]
    })
}

pub(super) fn query<R: Read + Seek>(
    class: u32,
    op: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(class, 0, 0, c);
    c.push(W::RefIsNull);
    if op != 0 {
        field(class, 1, 0, c);
        c.extend([W::I32Const(0), W::I32LtS, W::I32Or]);
    }
    c.push(W::If(BlockType::Empty));
    let message = literal(
        "A TypeInfoProvider cannot be queried outside of a startElement callback.",
        l,
    );
    exceptions::throw_new_with_message(l.exception(Builtin::IllegalStateException), message, c);
    c.push(W::End);
    if op != 0 {
        c.push(W::LocalGet(1));
        field(class, 1, 0, c);
        c.push(W::I32GeU);
        reject(Builtin::IndexOutOfBoundsException, l, c);
    }
    let index = || {
        if op == 0 {
            W::I32Const(-1)
        } else {
            W::LocalGet(1)
        }
    };
    streams::handle(class, 0, c);
    c.extend([
        index(),
        W::I32Const(op),
        W::Call(l.import(Import::XmlSchemaFlag)),
    ]);
    if op < 2 {
        c.push(W::If(BlockType::Result(PAYLOAD)));
        streams::handle(class, 0, c);
        c.extend([
            index(),
            W::StructNew(instance(DomTypeImpl, l)),
            W::Else,
            NONE,
            W::End,
        ]);
    }
}

fn item<R: Read + Seek>(op: i32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(FRAME),
        W::RefAsNonNull,
        W::LocalGet(INDEX),
        W::I32Const(op),
        W::I32Const(0),
        W::ArrayNewDefault(l.classes.load("[C")?),
        W::Call(l.import(Import::XmlSchemaItem)),
    ]);
    Ok(())
}

fn attributes<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let attrs = Builtin::Document(SaxAttributes2Impl);
    c.extend([
        W::StructNewDefault(instance(SaxAttributes2Impl, l)),
        W::LocalTee(ATTRS),
        W::LocalGet(4),
        W::Call(virtual_call(
            attrs,
            "setAttributes",
            "(Lorg/xml/sax/Attributes;)V",
            l,
        )?),
        W::LocalGet(ATTRS),
        W::Call(virtual_call(
            Builtin::Document(SaxAttributes),
            "getLength",
            "()I",
            l,
        )?),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(ATTRS),
    ]);
    for op in 2..=5 {
        if op == 5 {
            c.push(literal("CDATA", l));
        }
        item(op, l, c)?;
        c.push(W::StructNew(l.runtime_string()));
    }
    c.extend([W::Call(virtual_call(attrs,"addAttribute","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",l)?),
        W::LocalGet(ATTRS),W::LocalGet(INDEX),W::I32Const(0),W::Call(virtual_call(attrs,"setSpecified","(IZ)V",l)?),
        W::LocalGet(INDEX),W::I32Const(1),W::I32Add,W::LocalSet(INDEX),W::Br(0),W::End,W::End]);
    Ok(())
}

pub(super) fn element<R: Read + Seek>(
    class: u32,
    start: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (name, desc, count) = if start {
        (
            "startElement",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Lorg/xml/sax/Attributes;)V",
            4,
        )
    } else {
        (
            "endElement",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            3,
        )
    };
    let mut locals = vec![PAYLOAD; (5 - count) as usize];
    locals.extend([
        EXTERN,
        ValType::I32,
        EXTERN,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ]);
    field(class, SINK, 0, c);
    c.extend([W::LocalTee(5), W::RefIsNull]);
    reject(SAX, l, c);
    call(class, SINK, name, desc, count, l, c)?;
    if start {
        c.extend([W::LocalGet(0), cast(class)]);
        field(class, 3, 0, c);
        c.push(W::If(BlockType::Result(EXTERN)));
        resolver::resolve(class, true, true, l, c)?;
        c.push(W::Else);
        field(class, 1, 0, c);
        c.extend([W::End, store(class, GRAMMAR)]);
    }
    streams::handle(instance(SchemaEventSink, l), 5, c);
    field(class, GRAMMAR, 0, c);
    let flags = i32::from(start) | (i32::from(l.classes.target_release() == 8) << 2);
    c.extend([
        W::RefAsNonNull,
        W::I32Const(flags),
        W::Call(l.import(Import::XmlSchemaStep)),
        W::LocalSet(9),
        W::LocalSet(8),
        W::LocalSet(LENGTH),
        W::LocalSet(FRAME),
        W::LocalGet(9),
        W::I32Const(0),
        W::I32LtS,
    ]);
    reject(SAX, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(9),
        W::I32GeS,
        W::BrIf(1),
    ]);
    report_at(class, 0, Some((8, INDEX, (13, 13))), (11, 12), false, l, c)?;
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    field(class, OUTPUT, 0, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
    if start {
        attributes(l, c)?;
        c.extend([W::LocalGet(ATTRS), W::LocalSet(4)]);
    } else {
        item(6, l, c)?;
        c.extend([
            W::LocalTee(12),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        field(class, OUTPUT, 0, c);
        c.extend([
            W::LocalGet(12),
            W::I32Const(0),
            W::LocalGet(12),
            cast(l.classes.load("[C")?),
            W::ArrayLen,
            W::Call(virtual_call(
                Builtin::Document(SaxContentHandler),
                "characters",
                "([CII)V",
                l,
            )?),
            W::End,
        ]);
    }
    let provider = instance(TypeInfoProviderImpl, l);
    field(class, PROVIDER, 0, c);
    c.extend([
        W::LocalTee(ACTIVE),
        cast(provider),
        W::LocalGet(FRAME),
        store(provider, 0),
        W::LocalGet(ACTIVE),
        cast(provider),
        if start {
            W::LocalGet(LENGTH)
        } else {
            W::I32Const(-1)
        },
        store(provider, 1),
    ]);
    let clear = || {
        [
            W::LocalGet(ACTIVE),
            cast(provider),
            W::RefNull(RefType::EXTERNREF.heap_type),
            store(provider, 0),
        ]
    };
    exceptions::open_catch(c);
    call(class, OUTPUT, name, desc, count, l, c)?;
    c.extend(clear());
    c.push(W::Return);
    exceptions::close_catch(c);
    c.extend(clear());
    c.push(W::Throw(exceptions::TAG));
    Ok(locals)
}

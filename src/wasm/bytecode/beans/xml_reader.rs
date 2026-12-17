//! XMLDecoder and its SAX handler. Each open element owns its arguments.
//! Evaluate a parent on demand when a nested statement needs its receiver.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat::word, documents::Class as Doc, exceptions,
    link::NULL_REF,
};
use wasm_encoder::BlockType;
mod value;
const HANDLER: Builtin = Builtin::Beans(XmlHandler);
const SOURCE: Builtin = Builtin::Document(Doc::InputSource);
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const STR: Builtin = Builtin::String;
const LISTENER: Builtin = Builtin::Beans(ExceptionListener);
const DECODER: Builtin = Builtin::Beans(XMLDecoder);
const CREATE: &str = "(Ljava/lang/Object;Ljava/beans/ExceptionListener;Ljava/lang/ClassLoader;)Lorg/xml/sax/helpers/DefaultHandler;";
const EVAL: &str = "(Ljavawc/internal/BeanXmlElement;)Ljava/lang/Object;";
const RESOLVE: &str = "(Ljava/lang/String;)Ljava/lang/Class;";
const INPUT: u32 = 0;
const OWNER: u32 = 1;
const SINK: u32 = 2;
const PARSED: u32 = 3;
const POSITION: u32 = 4;
// Handler state
const ROOT: u32 = 0;
const ERRORS: u32 = 1;
const LOADER: u32 = 2;
const CURRENT: u32 = 3;
const IDS: u32 = 4;
const VALUES: u32 = 5;
// Element state
const PARENT: u32 = 0;
const TAG: u32 = 1;
const TYPE: u32 = 2;
const METHOD: u32 = 3;
const PROPERTY: u32 = 4;
const INDEX: u32 = 5;
const ID: u32 = 6;
const REF: u32 = 7;
const LENGTH: u32 = 8;
const FIELD: u32 = 9;
const CODE: u32 = 10;
const TEXT: u32 = 11;
const ARGS: u32 = 12;
const RESULT: u32 = 13;
const DONE: u32 = 14;
pub(super) const ELEMENT_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];
const NULL: W<'static> = W::RefNull(NULL_REF);
const EMPTY: W<'static> = W::If(BlockType::Empty);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(u32),
    Owner(bool),
    Listener(bool),
    Create,
    Read,
    Close,
    Start,
    End,
    Characters,
    Reset,
    Evaluate,
    Compute,
    Resolve,
}
impl Method {
    runtime_methods! {
       [pub(super) fn] class, name, descriptor => Self;
       (XMLDecoder,"<init>","(Lorg/xml/sax/InputSource;)V")=>Self::Init(0),
       (XMLDecoder,"<init>","(Ljava/io/InputStream;)V")=>Self::Init(1),
       (XMLDecoder,"<init>","(Ljava/io/InputStream;Ljava/lang/Object;)V")=>Self::Init(2),
       (XMLDecoder,"<init>","(Ljava/io/InputStream;Ljava/lang/Object;Ljava/beans/ExceptionListener;)V")=>Self::Init(3),
       (XMLDecoder,"<init>","(Ljava/io/InputStream;Ljava/lang/Object;Ljava/beans/ExceptionListener;Ljava/lang/ClassLoader;)V")=>Self::Init(4),
       (XMLDecoder,"setOwner",SET_OBJECT)=>Self::Owner(true),
       (XMLDecoder,"getOwner",GET_OBJECT)=>Self::Owner(false),
       (XMLDecoder,"setExceptionListener","(Ljava/beans/ExceptionListener;)V")=>Self::Listener(true),
       (XMLDecoder,"getExceptionListener","()Ljava/beans/ExceptionListener;")=>Self::Listener(false),
       (XMLDecoder,"createHandler",CREATE)=>Self::Create,
       (XMLDecoder,"readObject",GET_OBJECT)=>Self::Read,
       (XMLDecoder,"close","()V")=>Self::Close,
       (XmlHandler,"startDocument","()V")=>Self::Reset,
       (XmlHandler,"startElement","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Lorg/xml/sax/Attributes;)V")=>Self::Start,
       (XmlHandler,"endElement","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V")=>Self::End,
       (XmlHandler,"characters","([CII)V")=>Self::Characters,
       (XmlHandler,"evaluate",EVAL)=>Self::Evaluate,
       (XmlHandler,"compute",EVAL)=>Self::Compute,
       (XmlHandler,"resolve",RESOLVE)=>Self::Resolve,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Create => PUBLIC | STATIC,
            Self::Evaluate | Self::Compute | Self::Resolve => PRIVATE,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let h = l.builtin_instance(HANDLER);
        let f = l.builtin_instance(Builtin::Beans(XmlElement));
        match self {
            Self::Owner(true) => c.extend(set(class, OWNER, W::LocalGet(1))),
            Self::Owner(false) => c.extend(get(class, OWNER, 0)),
            Self::Listener(setter) => {
                c.extend(get(class, SINK, 0));
                c.push(cast(h));
                if setter {
                    listener(1, l, c);
                    c.push(put(h, ERRORS));
                } else {
                    c.push(read(h, ERRORS));
                }
            }
            Self::Create => {
                c.push(W::LocalGet(0));
                listener(1, l, c);
                c.extend([W::LocalGet(2), NULL, NULL, NULL, W::StructNew(h)]);
            }
            Self::Init(n) => {
                if n == 0 {
                    c.extend(set(class, INPUT, W::LocalGet(1)));
                } else {
                    let (ty, init) =
                        collections::constructor(class, SOURCE, "(Ljava/io/InputStream;)V", l)?;
                    c.extend([
                        l.new_object(ty),
                        W::LocalTee(n + 1),
                        W::LocalGet(1),
                        W::Call(init),
                    ]);
                    c.extend(set(class, INPUT, W::LocalGet(n + 1)));
                }
                let arg = |i| if n >= i { W::LocalGet(i) } else { NULL };
                c.extend(set(class, OWNER, arg(2)));
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(0),
                    arg(3),
                    arg(4),
                    W::Call(call(class, DECODER, "createHandler", CREATE, l)?),
                    put(class, SINK),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Read | Self::Close => return parse(class, h, matches!(self, Self::Read), l, c),
            Self::Reset => {
                c.extend(set(h, CURRENT, NULL));
                for (slot, ty) in [(IDS, MAP), (VALUES, LIST)] {
                    c.extend([W::LocalGet(0), cast(h)]);
                    empty_collection(h, ty, 1, l, c)?;
                    c.push(put(h, slot));
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Start => {
                c.extend([W::LocalGet(0), cast(h)]);
                c.extend(get(h, CURRENT, 0));
                c.push(W::LocalGet(3));
                let attr = virtual_call(
                    Builtin::Document(Doc::SaxAttributes),
                    "getValue",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?;
                for name in [
                    "class", "method", "property", "index", "id", "idref", "length", "field",
                    "code",
                ] {
                    c.extend([W::LocalGet(4), W::Call(word(name, l)), W::Call(attr)]);
                }
                c.push(W::Call(word("", l)));
                empty_collection(h, LIST, 5, l, c)?;
                c.extend([NULL, W::I32Const(0), W::StructNew(f), put(h, CURRENT)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Characters => {
                c.extend(get(h, CURRENT, 0));
                c.extend([
                    W::LocalTee(4),
                    W::RefIsNull,
                    EMPTY,
                    W::Return,
                    W::End,
                    W::LocalGet(4),
                    cast(f),
                ]);
                c.extend(get(f, TEXT, 4));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(call(h, STR, "valueOf", "([CII)Ljava/lang/String;", l)?),
                    W::Call(l.concatenate_strings(2)),
                    put(f, TEXT),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::End => return end(h, f, l, c),
            Self::Evaluate => return value::evaluate(h, f, l, c),
            Self::Compute => return value::compute(h, f, l, c),
            Self::Resolve => value::resolve(h, l, c)?,
        }
        Ok(vec![])
    }
}
fn put(ty: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: ty,
        field_index: slot,
    }
}
fn read(ty: u32, slot: u32) -> W<'static> {
    W::StructGet {
        struct_type_index: ty,
        field_index: slot,
    }
}
fn listener<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::StructNewDefault(l.builtin_instance(Builtin::Beans(DefaultExceptionListener))),
        W::Else,
        W::LocalGet(local),
        W::End,
    ]);
}
fn empty_collection<R: Read + Seek>(
    class: u32,
    ty: Builtin,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (instance, init) = collections::constructor(class, ty, "()V", l)?;
    c.extend([
        l.new_object(instance),
        W::LocalTee(tmp),
        W::Call(init),
        W::LocalGet(tmp),
    ]);
    Ok(())
}
fn helper<R: Read + Seek>(class: u32, name: &str, desc: &str, l: &mut Linker<R>) -> Result<u32> {
    Ok(
        l.special_call(class, &reference(HANDLER, name, desc), false)?
            .0,
    )
}
fn report<R: Read + Seek>(
    h: u32,
    sink: u32,
    error: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        W::I32Eqz,
        EMPTY,
        W::LocalGet(error),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    c.extend(get(h, ERRORS, sink));
    c.extend([
        W::LocalGet(error),
        W::Call(virtual_call(
            LISTENER,
            "exceptionThrown",
            "(Ljava/lang/Exception;)V",
            l,
        )?),
    ]);
    Ok(())
}
fn parse<R: Read + Seek>(
    class: u32,
    h: u32,
    reading: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend(get(class, INPUT, 0));
    c.extend([W::LocalTee(1), W::RefIsNull, EMPTY]);
    if reading {
        c.push(NULL);
    }
    c.extend([W::Return, W::End]);
    c.extend(get(class, SINK, 0));
    c.push(W::LocalSet(2));
    c.extend(get(class, PARSED, 0));
    c.extend([W::I32Eqz, EMPTY]);
    c.extend(set(class, PARSED, W::I32Const(1)));
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::Call(call(
            class,
            Builtin::Document(Doc::SaxFactory),
            "newInstance",
            "()Ljavax/xml/parsers/SAXParserFactory;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Document(Doc::SaxFactory),
            "newSAXParser",
            "()Ljavax/xml/parsers/SAXParser;",
            l,
        )?),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Document(Doc::SaxParser),
            "parse",
            "(Lorg/xml/sax/InputSource;Lorg/xml/sax/helpers/DefaultHandler;)V",
            l,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    report(h, 2, 3, l, c)?;
    c.extend([W::End, W::End]);
    if reading {
        c.extend(get(class, POSITION, 0));
        c.push(W::LocalSet(4));
        c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(4),
            W::I32Const(1),
            W::I32Add,
            put(class, POSITION),
        ]);
        c.extend(get(h, VALUES, 2));
        c.extend([W::LocalTee(3), W::RefIsNull, EMPTY]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        c.push(W::End);
        c.extend([
            W::LocalGet(4),
            W::LocalGet(3),
            W::Call(virtual_call(LIST, "size", "()I", l)?),
            W::I32GeU,
            EMPTY,
        ]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        c.extend([
            W::End,
            W::LocalGet(3),
            W::LocalGet(4),
            W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        ]);
    } else {
        for (name, desc) in [
            ("getCharacterStream", "()Ljava/io/Reader;"),
            ("getByteStream", "()Ljava/io/InputStream;"),
        ] {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(SOURCE, name, desc, l)?),
                W::LocalTee(3),
                W::RefIsNull,
                W::I32Eqz,
                EMPTY,
                W::Block(BlockType::Empty),
            ]);
            exceptions::open_catch(c);
            c.extend([
                W::LocalGet(3),
                W::Call(virtual_call(Builtin::Closeable, "close", "()V", l)?),
                W::Br(2),
            ]);
            exceptions::close_catch(c);
            report(h, 2, 3, l, c)?;
            c.extend([W::End, W::End]);
        }
    }
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
fn end<R: Read + Seek>(
    h: u32,
    f: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let equals = virtual_call(STR, "equals", EQUALS, l)?;
    c.extend(get(h, CURRENT, 0));
    c.push(W::LocalSet(4));
    c.extend(get(f, PARENT, 4));
    c.push(W::LocalSet(5));
    c.extend(set(h, CURRENT, W::LocalGet(5)));
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(4),
        W::Call(helper(h, "evaluate", EVAL, l)?),
        W::LocalSet(6),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    report(h, 0, 6, l, c)?;
    // Failed literal conversions still consume an argument slot. Failed
    // method and constructor calls have no result to append.
    c.extend([NULL, W::LocalSet(6)]);
    for tag in Primitive::VALUES
        .into_iter()
        .map(Primitive::name)
        .chain(["class"])
    {
        c.extend([
            W::LocalGet(3),
            W::Call(word(tag, l)),
            W::Call(equals),
            W::BrIf(0),
        ]);
    }
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(3),
        W::Call(word("void", l)),
        W::Call(equals),
        W::LocalGet(5),
        W::RefIsNull,
        W::I32Or,
        EMPTY,
        W::Return,
        W::End,
    ]);
    c.extend(get(f, TAG, 5));
    c.extend([
        W::Call(word("string", l)),
        W::Call(equals),
        EMPTY,
        W::LocalGet(5),
        cast(f),
    ]);
    c.extend(get(f, TEXT, 5));
    c.extend([
        W::LocalGet(6),
        W::Call(call(
            h,
            STR,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(2)),
        put(f, TEXT),
        W::Return,
        W::End,
    ]);
    c.extend(get(f, TAG, 5));
    c.extend([
        W::Call(word("java", l)),
        W::Call(equals),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    c.extend(get(h, VALUES, 0));
    c.push(W::Else);
    c.extend(get(f, ARGS, 5));
    c.extend([
        W::End,
        W::LocalGet(6),
        W::Call(virtual_call(LIST, "add", EQUALS, l)?),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD; 3])
}

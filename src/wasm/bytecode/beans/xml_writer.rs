//! XML persistence over guest streams. References are scoped to a flush batch.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat::word, exceptions, link::NULL_REF, writers,
};
use wasm_encoder::BlockType;

const XML: Builtin = Builtin::Beans(XMLEncoder);
const BASE: Builtin = Builtin::Beans(Encoder);
const MAP: Builtin = Builtin::Collections(collections::Class::IdentityHashMap);
const WRITER: Builtin = Builtin::Writer(writers::Class::Writer);
const STREAM: Builtin = Builtin::Writer(writers::Class::OutputStreamWriter);
const PD: Builtin = Builtin::Beans(PropertyDescriptor);
const OUT: u32 = 4;
const OWNER: u32 = 5;
const IDS: u32 = 6;
const CHARSET: u32 = 7;
const DECLARE: u32 = 8;
const INDENT: u32 = 9;
const STARTED: u32 = 10;
const DEPTH: u32 = 11;
const EXPR_WRITE: &str = "(Ljava/beans/Expression;)V";
const STMT_WRITE: &str = "(Ljava/beans/Statement;)V";
const INIT: &str = "(Ljava/io/OutputStream;Ljava/lang/String;ZI)V";
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Owner(bool),
    Flush(bool),
    Write,
    Statement,
    Expression,
    Header,
    Line,
    Escape,
    Value,
    Properties,
    Array,
    List,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (XMLEncoder, "<init>", "(Ljava/io/OutputStream;)V") => Self::Init(false),
        (XMLEncoder, "<init>", INIT) => Self::Init(true),
        (XMLEncoder, "setOwner", SET_OBJECT) => Self::Owner(true),
        (XMLEncoder, "getOwner", GET_OBJECT) => Self::Owner(false),
        (XMLEncoder, "writeObject", SET_OBJECT) => Self::Write,
        (XMLEncoder, "writeStatement", STMT_WRITE) => Self::Statement,
        (XMLEncoder, "writeExpression", EXPR_WRITE) => Self::Expression,
        (XMLEncoder, "flush", "()V") => Self::Flush(false),
        (XMLEncoder, "close", "()V") => Self::Flush(true),
        (XMLEncoder, "writeHeader", "()V") => Self::Header,
        (XMLEncoder, "indent", "()V") => Self::Line,
        (XMLEncoder, "escape", SET_STRING) => Self::Escape,
        (XMLEncoder, "writeValue", SET_OBJECT) => Self::Value,
        (XMLEncoder, "writeProperties", SET_OBJECT) => Self::Properties,
        (XMLEncoder, "writeArray", SET_OBJECT) => Self::Array,
        (XMLEncoder, "writeList", SET_OBJECT) => Self::List,
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Header
            | Self::Line
            | Self::Escape
            | Self::Value
            | Self::Properties
            | Self::Array
            | Self::List => PRIVATE,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let io = Output {
            class,
            write: virtual_call(WRITER, "write", SET_STRING, l)?,
        };
        match self {
            Self::Init(false) => {
                let init = l
                    .construct(class, &reference(XML, "<init>", INIT), class, class)?
                    .unwrap();
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(word("UTF-8", l)),
                    W::I32Const(1),
                    W::I32Const(0),
                    W::Call(init),
                ]);
            }
            Self::Init(true) => {
                let base = l.classes.load_builtin(BASE);
                let init = l
                    .construct(class, &reference(BASE, "<init>", "()V"), base, class)?
                    .unwrap();
                c.extend([W::LocalGet(0), W::Call(init)]);
                for (test, msg) in [
                    (
                        vec![W::LocalGet(1), W::RefIsNull],
                        "the output stream cannot be null",
                    ),
                    (
                        vec![W::LocalGet(4), W::I32Const(0), W::I32LtS],
                        "the indentation must be >= 0",
                    ),
                ] {
                    c.extend(test);
                    c.push(W::If(BlockType::Empty));
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::IllegalArgumentException),
                        W::Call(word(msg, l)),
                        c,
                    );
                    c.push(W::End);
                }
                let (ty, init) = collections::constructor(
                    class,
                    STREAM,
                    "(Ljava/io/OutputStream;Ljava/lang/String;)V",
                    l,
                )?;
                c.extend([
                    l.new_object(ty),
                    W::LocalTee(5),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(init),
                ]);
                c.extend(set(class, OUT, W::LocalGet(5)));
                for (slot, local) in [(CHARSET, 2), (DECLARE, 3), (INDENT, 4)] {
                    c.extend(set(class, slot, W::LocalGet(local)));
                }
                let (ty, init) = collections::constructor(class, MAP, "()V", l)?;
                c.extend([l.new_object(ty), W::LocalTee(5), W::Call(init)]);
                c.extend(set(class, IDS, W::LocalGet(5)));
                return Ok(vec![PAYLOAD]);
            }
            Self::Owner(true) => c.extend(set(class, OWNER, W::LocalGet(1))),
            Self::Owner(false) => c.extend(get(class, OWNER, 0)),
            Self::Line => {
                c.extend(get(class, INDENT, 0));
                c.extend(get(class, DEPTH, 0));
                c.extend([
                    W::I32Add,
                    W::LocalSet(1),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::BrIf(1),
                ]);
                io.text(" ", l, c);
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Sub,
                    W::LocalSet(1),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                return Ok(vec![ValType::I32]);
            }
            Self::Header => {
                c.extend(get(class, STARTED, 0));
                c.extend([W::If(BlockType::Empty), W::Return, W::End]);
                c.extend(set(class, STARTED, W::I32Const(1)));
                c.extend(get(class, DECLARE, 0));
                c.push(W::If(BlockType::Empty));
                io.text("<?xml version=\"1.0\" encoding=\"", l, c);
                c.extend(get(class, OUT, 0));
                c.extend(get(class, CHARSET, 0));
                c.push(W::Call(io.write));
                io.text("\"?>\n", l, c);
                c.push(W::End);
                io.helper("indent", "()V", l, c)?;
                io.text("<java version=\"", l, c);
                c.extend([
                    W::LocalGet(0),
                    W::Call(word("java.version", l)),
                    W::Call(word("", l)),
                    W::Call(call(
                        class,
                        Builtin::System,
                        "getProperty",
                        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(io.target("escape", SET_STRING, l)?),
                ]);
                io.text("\" class=\"java.beans.XMLDecoder\">\n", l, c);
                c.extend(set(class, DEPTH, W::I32Const(1)));
            }
            Self::Flush(close) => {
                io.helper("writeHeader", "()V", l, c)?;
                if close {
                    c.extend(set(class, DEPTH, W::I32Const(0)));
                    io.helper("indent", "()V", l, c)?;
                    io.text("</java>\n", l, c);
                }
                c.extend(get(class, IDS, 0));
                c.push(W::Call(virtual_call(MAP, "clear", "()V", l)?));
                c.extend(get(class, OUT, 0));
                c.push(W::Call(virtual_call(
                    WRITER,
                    if close { "close" } else { "flush" },
                    "()V",
                    l,
                )?));
            }
            Self::Write => {
                exceptions::open_catch(c);
                io.helper("writeHeader", "()V", l, c)?;
                io.helper("indent", "()V", l, c)?;
                io.value(1, l, c)?;
                io.text("\n", l, c);
                c.push(W::Return);
                exceptions::close_catch(c);
                c.extend([
                    W::LocalTee(2),
                    W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Throw(exceptions::TAG),
                    W::End,
                ]);
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        BASE,
                        "getExceptionListener",
                        "()Ljava/beans/ExceptionListener;",
                        l,
                    )?),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Beans(ExceptionListener),
                        "exceptionThrown",
                        "(Ljava/lang/Exception;)V",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Expression | Self::Statement => {
                let (name, desc) = if matches!(self, Self::Expression) {
                    ("writeExpression", EXPR_WRITE)
                } else {
                    ("writeStatement", STMT_WRITE)
                };
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(
                        l.special_call(class, &reference(BASE, name, desc), false)?
                            .0,
                    ),
                ]);
            }
            Self::Escape => return io.escape(l, c),
            Self::Value => return io.encode(l, c),
            Self::Array | Self::List => return io.sequence(matches!(self, Self::List), l, c),
            Self::Properties => return io.properties(l, c),
        }
        Ok(vec![])
    }
}

struct Output {
    class: u32,
    write: u32,
}
impl Output {
    fn text<R: Read + Seek>(&self, s: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
        c.extend(get(self.class, OUT, 0));
        c.extend([W::Call(word(s, l)), W::Call(self.write)]);
    }
    fn helper<R: Read + Seek>(
        &self,
        name: &str,
        desc: &str,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        c.extend([W::LocalGet(0), W::Call(self.target(name, desc, l)?)]);
        Ok(())
    }
    fn target<R: Read + Seek>(&self, name: &str, desc: &str, l: &mut Linker<R>) -> Result<u32> {
        Ok(
            l.special_call(self.class, &reference(XML, name, desc), false)?
                .0,
        )
    }
    fn value<R: Read + Seek>(
        &self,
        local: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(local),
            W::Call(self.target("writeValue", SET_OBJECT, l)?),
        ]);
        Ok(())
    }
    fn escape<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::String, "charAt", "(I)C", l)?),
            W::LocalSet(3),
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(2),
        ]);
        for (ch, entity) in [
            ('&', "&amp;"),
            ('<', "&lt;"),
            ('>', "&gt;"),
            ('"', "&quot;"),
            ('\'', "&apos;"),
            ('\r', "&#13;"),
        ] {
            c.extend([
                W::LocalGet(3),
                W::I32Const(ch as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            self.text(entity, l, c);
            c.extend([W::Br(1), W::End]);
        }
        // XML 1.0 cannot carry isolated surrogates, control characters or FFFE/FFFF.
        c.extend([
            W::LocalGet(3),
            W::I32Const(32),
            W::I32LtU,
            W::LocalGet(3),
            W::I32Const(9),
            W::I32Ne,
            W::I32And,
            W::LocalGet(3),
            W::I32Const(10),
            W::I32Ne,
            W::I32And,
            W::LocalGet(3),
            W::I32Const(0xd800),
            W::I32Sub,
            W::I32Const(0x800),
            W::I32LtU,
            W::I32Or,
            W::LocalGet(3),
            W::I32Const(0xfffe),
            W::I32GeU,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        self.text("<char code=\"#", l, c);
        c.extend(get(self.class, OUT, 0));
        c.extend([
            W::LocalGet(3),
            W::Call(call(
                self.class,
                Builtin::Wrapper(Primitive::Int),
                "toHexString",
                "(I)Ljava/lang/String;",
                l,
            )?),
            W::Call(self.write),
        ]);
        self.text("\"/>", l, c);
        c.push(W::Else);
        c.extend(get(self.class, OUT, 0));
        c.extend([
            W::LocalGet(3),
            W::Call(virtual_call(WRITER, "write", "(I)V", l)?),
            W::End,
            W::Br(0),
            W::End,
            W::End,
        ]);
        Ok(vec![ValType::I32; 2])
    }
    fn encode<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let escape = self.target("escape", SET_STRING, l)?;
        let ty = self.class;
        c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        self.text("<null/>", l, c);
        c.extend([W::Return, W::End]);
        c.extend(get(ty, OWNER, 0));
        c.extend([W::LocalGet(1), W::RefEq, W::If(BlockType::Empty)]);
        self.text("<object property=\"owner\"/>", l, c);
        c.extend([W::Return, W::End]);
        for builtin in [Builtin::String, Builtin::Class]
            .into_iter()
            .chain(Primitive::VALUES.into_iter().map(Builtin::Wrapper))
        {
            let tag = match builtin {
                Builtin::String => "string",
                Builtin::Class => "class",
                Builtin::Wrapper(p) => p.name(),
                _ => unreachable!(),
            };
            c.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(builtin))),
                W::If(BlockType::Empty),
            ]);
            self.text(&format!("<{tag}>"), l, c);
            c.extend([W::LocalGet(0), W::LocalGet(1)]);
            if builtin == Builtin::Class {
                c.push(W::Call(virtual_call(
                    Builtin::Class,
                    "getName",
                    GET_STRING,
                    l,
                )?));
            } else if builtin != Builtin::String {
                c.push(W::Call(virtual_call(
                    Builtin::Object,
                    "toString",
                    GET_STRING,
                    l,
                )?));
            }
            c.push(W::Call(escape));
            self.text(&format!("</{tag}>"), l, c);
            c.extend([W::Return, W::End]);
        }
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::Enum))),
            W::If(BlockType::Empty),
        ]);
        self.text("<object class=\"java.lang.Enum\" method=\"valueOf\">", l, c);
        for (name, desc) in [("getDeclaringClass", GET_CLASS), ("name", GET_STRING)] {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::Enum, name, desc, l)?),
                W::Call(self.target("writeValue", SET_OBJECT, l)?),
            ]);
        }
        self.text("</object>", l, c);
        c.extend([W::Return, W::End]);
        c.extend(get(ty, IDS, 0));
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                MAP,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        self.text("<object idref=\"o", l, c);
        c.extend(get(ty, OUT, 0));
        c.extend([W::LocalGet(2), W::Call(self.write)]);
        self.text("\"/>", l, c);
        c.extend([W::Return, W::End]);
        c.extend(get(ty, IDS, 0));
        c.extend([
            W::Call(virtual_call(MAP, "size", "()I", l)?),
            W::Call(call(
                ty,
                Builtin::String,
                "valueOf",
                "(I)Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(2),
        ]);
        c.extend(get(ty, IDS, 0));
        c.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                MAP,
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::Drop,
        ]);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
            W::LocalTee(3),
            W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
            W::If(BlockType::Empty),
        ]);
        self.text("<array id=\"o", l, c);
        c.extend(get(ty, OUT, 0));
        c.extend([W::LocalGet(2), W::Call(self.write)]);
        self.text("\" class=\"", l, c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Class,
                "getComponentType",
                GET_CLASS,
                l,
            )?),
            W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, l)?),
            W::Call(escape),
        ]);
        self.text("\" length=\"", l, c);
        c.extend(get(ty, OUT, 0));
        c.extend([
            W::LocalGet(1),
            W::Call(call(
                ty,
                Builtin::ReflectArray,
                "getLength",
                "(Ljava/lang/Object;)I",
                l,
            )?),
            W::Call(call(
                ty,
                Builtin::String,
                "valueOf",
                "(I)Ljava/lang/String;",
                l,
            )?),
            W::Call(self.write),
        ]);
        self.text("\">", l, c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(self.target("writeArray", SET_OBJECT, l)?),
        ]);
        self.text("</array>", l, c);
        c.extend([W::Return, W::End]);
        self.text("<object id=\"o", l, c);
        c.extend(get(ty, OUT, 0));
        c.extend([W::LocalGet(2), W::Call(self.write)]);
        self.text("\" class=\"", l, c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(3),
            W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, l)?),
            W::Call(escape),
        ]);
        self.text("\">", l, c);
        let list = l
            .classes
            .load_builtin(Builtin::Collections(collections::Class::List));
        c.extend([
            W::Call(l.class_mirror(list).1),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Class,
                "isInstance",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(self.target("writeList", SET_OBJECT, l)?),
            W::Else,
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(self.target("writeProperties", SET_OBJECT, l)?),
            W::End,
        ]);
        self.text("</object>", l, c);
        Ok(vec![PAYLOAD; 2])
    }
    fn sequence<R: Read + Seek>(
        &self,
        list: bool,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let owner = Builtin::Collections(collections::Class::List);
        let len = if list {
            virtual_call(owner, "size", "()I", l)?
        } else {
            call(
                self.class,
                Builtin::ReflectArray,
                "getLength",
                "(Ljava/lang/Object;)I",
                l,
            )?
        };
        let get_item = if list {
            virtual_call(owner, "get", "(I)Ljava/lang/Object;", l)?
        } else {
            call(
                self.class,
                Builtin::ReflectArray,
                "get",
                "(Ljava/lang/Object;I)Ljava/lang/Object;",
                l,
            )?
        };
        c.extend([
            W::LocalGet(1),
            W::Call(len),
            W::LocalSet(2),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::LocalGet(2),
            W::I32GeU,
            W::BrIf(1),
        ]);
        if list {
            self.text("<void method=\"add\">", l, c);
        } else {
            self.text("<void index=\"", l, c);
            c.extend(get(self.class, OUT, 0));
            c.extend([
                W::LocalGet(3),
                W::Call(call(
                    self.class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::Call(self.write),
            ]);
            self.text("\">", l, c);
        }
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(get_item),
            W::Call(self.target("writeValue", SET_OBJECT, l)?),
        ]);
        self.text("</void>", l, c);
        c.extend([
            W::LocalGet(3),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(3),
            W::Br(0),
            W::End,
            W::End,
        ]);
        Ok(vec![ValType::I32; 2])
    }
    fn properties<R: Read + Seek>(
        &self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let props = l.classes.load("[Ljava/beans/PropertyDescriptor;")?;
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
            W::Call(call(
                self.class,
                Builtin::Beans(Introspector),
                "getBeanInfo",
                info::DISCOVER,
                l,
            )?),
            W::Call(virtual_call(
                Builtin::Beans(BeanInfo),
                "getPropertyDescriptors",
                "()[Ljava/beans/PropertyDescriptor;",
                l,
            )?),
            W::LocalSet(2),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::LocalGet(2),
            cast(props),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(2),
            cast(props),
            W::LocalGet(3),
            W::ArrayGet(props),
            W::LocalSet(4),
            W::LocalGet(3),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(3),
            W::LocalGet(4),
            W::Call(virtual_call(PD, "getReadMethod", GET_METHOD, l)?),
            W::LocalTee(5),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(4),
            W::Call(virtual_call(PD, "getWriteMethod", GET_METHOD, l)?),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(4),
            W::Call(word("transient", l)),
            W::Call(virtual_call(
                Builtin::Beans(FeatureDescriptor),
                "getValue",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                l,
            )?),
            W::I32Const(1),
            W::Call(call(
                self.class,
                Builtin::Wrapper(Primitive::Boolean),
                "valueOf",
                "(Z)Ljava/lang/Boolean;",
                l,
            )?),
            W::RefEq,
            W::BrIf(0),
            W::LocalGet(5),
            W::LocalGet(1),
            W::RefNull(NULL_REF),
            W::Call(virtual_call(
                Builtin::Method,
                "invoke",
                "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::LocalSet(6),
        ]);
        self.text("<void property=\"", l, c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Beans(FeatureDescriptor),
                "getName",
                GET_STRING,
                l,
            )?),
            W::Call(self.target("escape", SET_STRING, l)?),
        ]);
        self.text("\">", l, c);
        self.value(6, l, c)?;
        self.text("</void>", l, c);
        c.extend([W::Br(0), W::End, W::End]);
        Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD])
    }
}

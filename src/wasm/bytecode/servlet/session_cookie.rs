//! Per-context SessionCookieConfig and its live startup attribute map.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body,
            boxing::Primitive,
            collections::Class as Collection,
            concat::word,
            documents::{throw, virtual_call},
            exceptions::{Builtin, PAYLOAD},
            instant::static_call,
            link::{Linker, NULL_REF},
            sam::COMPARATOR,
        },
    },
};

use super::{
    Class,
    emit::{cast, get, set},
    parameters::nullable_text,
};

pub(super) const CONTEXT_CONFIG: u32 = 8;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 3];
const NAME: u32 = 0;
const DESCRIPTOR: u32 = 1;
const ATTRIBUTES: u32 = 2;
const SET_ATTRIBUTE: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const MAP: Builtin = Builtin::Collections(Collection::Map);
const COOKIE: Builtin = Builtin::Servlet(Class::SessionCookieConfig);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Name,
    SetName,
    Comment(bool),
    Attribute,
    Attributes,
    SetAttribute,
    Typed(Kind, bool),
    Compare,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Domain,
    Path,
    MaxAge,
    HttpOnly,
    Secure,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Self::Domain => "Domain",
            Self::Path => "Path",
            Self::MaxAge => "Max-Age",
            Self::HttpOnly => "HttpOnly",
            Self::Secure => "Secure",
        }
    }
}

fn string_call<R: Read + Seek>(
    class: u32,
    primitive: Primitive,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    static_call(class, Builtin::Wrapper(primitive), name, descriptor, linker)
}

fn map_put<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )
}

fn map<R: Read + Seek>(
    class: u32,
    map: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (pairs, cursor) = (map + 1, map + 2);
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let tree = linker.builtin_instance(Builtin::Collections(Collection::TreeMap));
    let comparator = linker.builtin_instance(Builtin::Servlet(Class::SessionCookieComparator));
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: Collection::TreeMap.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/util/Comparator;)V".into(),
            },
            tree,
            tree,
        )?
        .expect("TreeMap comparator initialization");
    let put = map_put(linker)?;
    code.extend(get(class, ATTRIBUTES, 0));
    code.extend([
        W::LocalTee(map),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(tree),
        W::LocalTee(map),
        W::StructNewDefault(comparator),
        W::Call(constructor),
    ]);
    code.extend(get(class, DESCRIPTOR, 0));
    code.extend([
        W::LocalSet(pairs),
        W::I32Const(0),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::LocalGet(pairs),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(map),
        W::LocalGet(pairs),
        cast(strings),
        W::LocalGet(cursor),
        W::ArrayGet(strings),
        W::LocalGet(pairs),
        cast(strings),
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(strings),
        W::Call(put),
        W::Drop,
        W::LocalGet(cursor),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(map),
        set(class, ATTRIBUTES),
        W::End,
        W::LocalGet(map),
    ]);
    Ok(())
}

fn text_local<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    nullable_text(local, linker.runtime_string(), chars, code);
    Ok(())
}

fn validate_name<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    text_local(local, linker, code)?;
    code.extend([
        W::Call(linker.import(Import::ServletCookieName)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
    Ok(())
}

fn typed<R: Read + Seek>(
    class: u32,
    kind: Kind,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let key = word(kind.key(), linker);
    code.extend([W::LocalGet(0), W::Call(key)]);
    if write {
        code.push(W::LocalGet(1));
        match kind {
            Kind::Domain | Kind::Path => {}
            Kind::HttpOnly | Kind::Secure => {
                code.push(W::Call(string_call(
                    class,
                    Primitive::Boolean,
                    "toString",
                    "(Z)Ljava/lang/String;",
                    linker,
                )?));
            }
            Kind::MaxAge => {
                code.push(W::Call(string_call(
                    class,
                    Primitive::Int,
                    "toString",
                    "(I)Ljava/lang/String;",
                    linker,
                )?));
            }
        }
        code.push(W::Call(virtual_call(
            COOKIE,
            "setAttribute",
            SET_ATTRIBUTE,
            linker,
        )?));
        return Ok(Vec::new());
    }
    code.push(W::Call(virtual_call(
        COOKIE,
        "getAttribute",
        super::QUERY_STRING,
        linker,
    )?));
    match kind {
        Kind::Domain | Kind::Path => Ok(Vec::new()),
        Kind::Secure | Kind::HttpOnly => {
            code.push(W::Call(string_call(
                class,
                Primitive::Boolean,
                "parseBoolean",
                "(Ljava/lang/String;)Z",
                linker,
            )?));
            Ok(Vec::new())
        }
        Kind::MaxAge => {
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(-1),
                W::Else,
                W::LocalGet(1),
                W::Call(string_call(
                    class,
                    Primitive::Int,
                    "parseInt",
                    "(Ljava/lang/String;)I",
                    linker,
                )?),
                W::End,
            ]);
            Ok(vec![PAYLOAD])
        }
    }
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Name => {
                code.extend(get(class, NAME, 0));
                Vec::new()
            }
            Self::SetName => {
                super::context_settings::check_starting(linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend([
                    W::LocalGet(1),
                    W::Call(word("", linker)),
                    W::Call(linker.string_equals()),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                validate_name(1, linker, &mut code)?;
                code.extend([W::End, W::End, W::I32Const(1)]);
                text_local(1, linker, &mut code)?;
                let chars = linker.classes.load("[C")?;
                code.extend([
                    W::RefNull(wasm_encoder::HeapType::Concrete(chars)),
                    W::Call(linker.import(Import::ServletSessionCookieConfigure)),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, NAME),
                ]);
                Vec::new()
            }
            Self::Comment(write) => {
                if write {
                    super::context_settings::check_starting(linker, &mut code);
                } else {
                    code.push(W::RefNull(NULL_REF));
                }
                Vec::new()
            }
            Self::Attributes | Self::Attribute => {
                let all = matches!(self, Self::Attributes);
                map(class, if all { 1 } else { 2 }, linker, &mut code)?;
                if all {
                    code.push(W::Call(static_call(
                        class,
                        Builtin::Collections(Collection::Collections),
                        "unmodifiableMap",
                        "(Ljava/util/Map;)Ljava/util/Map;",
                        linker,
                    )?));
                } else {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            MAP,
                            "get",
                            "(Ljava/lang/Object;)Ljava/lang/Object;",
                            linker,
                        )?),
                    ]);
                }
                vec![PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::SetAttribute => {
                super::context_settings::check_starting(linker, &mut code);
                validate_name(1, linker, &mut code)?;
                let equals = virtual_call(
                    Builtin::String,
                    "equalsIgnoreCase",
                    "(Ljava/lang/String;)Z",
                    linker,
                )?;
                // Version is obsolete and excluded from the configuration view.
                code.extend([
                    W::LocalGet(1),
                    W::Call(word("Version", linker)),
                    W::Call(equals),
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::Call(word("Max-Age", linker)),
                    W::Call(equals),
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Call(string_call(
                        class,
                        Primitive::Int,
                        "parseInt",
                        "(Ljava/lang/String;)I",
                        linker,
                    )?),
                    W::Drop,
                    W::End,
                ]);
                map(class, 3, linker, &mut code)?;
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(map_put(linker)?),
                    W::Drop,
                    W::I32Const(0),
                ]);
                text_local(1, linker, &mut code)?;
                text_local(2, linker, &mut code)?;
                code.push(W::Call(
                    linker.import(Import::ServletSessionCookieConfigure),
                ));
                vec![PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::Typed(kind, write) => typed(class, kind, write, linker, &mut code)?,
            Self::Compare => {
                let string = linker.runtime_string();
                for local in [1, 2] {
                    code.push(W::LocalGet(local));
                    linker.checked_cast(string, 3, &mut code);
                }
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "compareToIgnoreCase",
                    "(Ljava/lang/String;)I",
                    linker,
                )?));
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) const COMPARATOR_INTERFACE: Builtin = Builtin::Sam(COMPARATOR);

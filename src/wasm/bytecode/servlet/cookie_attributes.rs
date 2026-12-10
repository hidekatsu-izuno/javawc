//! Live views over the ordered attribute pairs stored on a Servlet cookie.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body,
            collections::Class as Collection,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class,
    cookies::ATTRIBUTES,
    emit::{cast, get, set},
};

const LIVE_COOKIE: u32 = 0;
const PROJECTION: u32 = 1;
const KEYS: i32 = 0;
const VALUES: i32 = 1;
const ENTRIES: i32 = 2;
const GET: &str = "()Ljava/lang/Object;";
const CONTAINS: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Size,
    Get(bool),
    ContainsValue,
    KeySet,
    Values,
    EntrySet,
    SetContains,
    Iterator,
    HasNext,
    Next,
    EntryKey,
    EntryValue,
    EntryDelegate(&'static str, &'static str),
}

pub(super) fn attributes<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let collections = Collection::Collections.name();
    code.extend(get(class, ATTRIBUTES, 0));
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend([
        W::Call(static_call(
            class,
            collections,
            "emptyMap",
            "()Ljava/util/Map;",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    let view = linker.builtin_instance(Builtin::Servlet(Class::CookieViewMap));
    code.extend([
        W::LocalGet(0),
        W::StructNew(view),
        W::Call(static_call(
            class,
            collections,
            "unmodifiableMap",
            "(Ljava/util/Map;)Ljava/util/Map;",
            linker,
        )?),
    ]);
    Ok(())
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let cookie = linker.classes.load_builtin(Builtin::Servlet(Class::Cookie));
        let pairs = linker.classes.load("[Ljava/lang/Object;")?;
        let locals = match self {
            Self::Size => {
                cookie_pairs(class, cookie, 0, &mut code);
                code.extend([cast(pairs), W::ArrayLen, W::I32Const(1), W::I32ShrU]);
                Vec::new()
            }
            Self::Get(contains) => {
                code.extend(get(class, LIVE_COOKIE, 0));
                code.push(W::LocalSet(2));
                lookup(cookie, pairs, 2, 1, 3, linker, &mut code);
                if contains {
                    code.extend([W::RefIsNull, W::I32Eqz]);
                }
                vec![PAYLOAD; 2]
            }
            Self::ContainsValue => {
                view(class, VALUES, linker, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        class,
                        Builtin::Collections(Collection::Collection),
                        "contains",
                        CONTAINS,
                        linker,
                    )?),
                ]);
                Vec::new()
            }
            Self::KeySet | Self::Values | Self::EntrySet => {
                view(
                    class,
                    match self {
                        Self::KeySet => KEYS,
                        Self::Values => VALUES,
                        _ => ENTRIES,
                    },
                    linker,
                    &mut code,
                );
                Vec::new()
            }
            Self::SetContains => {
                contains(class, cookie, pairs, linker, &mut code)?;
                vec![PAYLOAD; 4]
            }
            Self::Iterator => {
                let iterator = linker.builtin_instance(Builtin::Servlet(Class::CookieViewIterator));
                code.extend(get(class, LIVE_COOKIE, 0));
                cookie_pairs(class, cookie, 0, &mut code);
                code.extend([W::I32Const(0)]);
                code.extend(get(class, PROJECTION, 0));
                code.push(W::StructNew(iterator));
                Vec::new()
            }
            Self::HasNext => {
                has_next(class, pairs, &mut code);
                Vec::new()
            }
            Self::Next => {
                next(class, cookie, pairs, linker, &mut code)?;
                vec![PAYLOAD; 3]
            }
            Self::EntryKey => {
                code.extend(get(class, 1, 0));
                Vec::new()
            }
            Self::EntryValue => {
                entry_value(class, cookie, pairs, 1, linker, &mut code);
                vec![PAYLOAD; 3]
            }
            Self::EntryDelegate(name, descriptor) => {
                let snapshot = Builtin::Collections(Collection::SimpleImmutableEntry);
                let implementation = linker.builtin_instance(snapshot);
                let params = u32::from(name == "equals");
                code.extend(get(class, 1, 0));
                entry_value(class, cookie, pairs, 1 + params, linker, &mut code);
                code.push(W::StructNew(implementation));
                code.extend((1..=params).map(W::LocalGet));
                code.push(W::Call(virtual_call(
                    class, snapshot, name, descriptor, linker,
                )?));
                vec![PAYLOAD; 3]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn view<R: Read + Seek>(
    class: u32,
    projection: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let owner = if projection == VALUES {
        Class::CookieViewValues
    } else {
        Class::CookieViewSet
    };
    code.extend(get(class, LIVE_COOKIE, 0));
    code.extend([
        W::I32Const(projection),
        W::StructNew(linker.builtin_instance(Builtin::Servlet(owner))),
    ]);
}

fn cookie_pairs(class: u32, cookie: u32, receiver: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, LIVE_COOKIE, receiver));
    code.extend([
        cast(cookie),
        W::StructGet {
            struct_type_index: cookie,
            field_index: ATTRIBUTES,
        },
    ]);
}

fn lookup<R: Read + Seek>(
    cookie: u32,
    pairs: u32,
    owner: u32,
    key: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let string = linker.runtime_string();
    code.extend(get(cookie, ATTRIBUTES, owner));
    code.extend([
        cast(pairs),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    code.extend([W::LocalGet(owner), cast(cookie), W::LocalGet(key)]);
    exceptions::check_nonnull(code, key, linker.exception(Builtin::NullPointerException));
    linker.checked_cast(string, scratch, code);
    code.extend([
        cast(string),
        W::Call(linker.import(Import::ServletCookieAttribute)),
        W::End,
    ]);
}

fn contains<R: Read + Seek>(
    class: u32,
    cookie: u32,
    pairs: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ARGUMENT: u32 = 1;
    const OWNER: u32 = 2;
    const KEY: u32 = 3;
    const SCRATCH: u32 = 4;
    const FOUND: u32 = 5;
    code.extend(get(class, LIVE_COOKIE, 0));
    code.push(W::LocalSet(OWNER));
    code.extend(get(class, PROJECTION, 0));
    code.extend([W::I32Const(KEYS), W::I32Eq, W::If(BlockType::Empty)]);
    lookup(cookie, pairs, OWNER, ARGUMENT, SCRATCH, linker, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::Return, W::End]);
    let entry = Builtin::Collections(Collection::MapEntry);
    let entry_type = linker.classes.load_builtin(entry);
    code.push(W::LocalGet(ARGUMENT));
    linker.type_test(entry_type, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(ARGUMENT),
        W::Call(virtual_call(class, entry, "getKey", GET, linker)?),
        W::LocalSet(KEY),
    ]);
    lookup(cookie, pairs, OWNER, KEY, SCRATCH, linker, code);
    code.extend([
        W::LocalTee(FOUND),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(FOUND),
        W::LocalGet(ARGUMENT),
        W::Call(virtual_call(class, entry, "getValue", GET, linker)?),
        W::Call(static_call(
            class,
            "java/util/Objects",
            "equals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            linker,
        )?),
    ]);
    Ok(())
}

const SNAPSHOT: u32 = 1;
const POSITION: u32 = 2;
const ITERATOR_PROJECTION: u32 = 3;

fn has_next(class: u32, pairs: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, POSITION, 0));
    code.extend(get(class, SNAPSHOT, 0));
    code.extend([cast(pairs), W::ArrayLen, W::I32LtU]);
}

fn next<R: Read + Seek>(
    class: u32,
    cookie: u32,
    pairs: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const OWNER: u32 = 1;
    const KEY: u32 = 2;
    const SCRATCH: u32 = 3;
    has_next(class, pairs, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NoSuchElementException),
    ));
    code.push(W::End);
    code.extend(get(class, LIVE_COOKIE, 0));
    code.push(W::LocalSet(OWNER));
    cookie_pairs(class, cookie, 0, code);
    code.extend(get(class, SNAPSHOT, 0));
    code.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OWNER),
        cast(cookie),
    ]);
    code.extend(get(class, SNAPSHOT, 0));
    code.extend([
        cast(pairs),
        W::Call(linker.import(Import::ServletCookieAttributeKeysEqual)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.extend([W::End, W::End]);
    code.extend(get(class, SNAPSHOT, 0));
    code.push(cast(pairs));
    code.extend(get(class, POSITION, 0));
    code.extend([
        W::ArrayGet(pairs),
        W::LocalSet(KEY),
        W::LocalGet(0),
        cast(class),
    ]);
    code.extend(get(class, POSITION, 0));
    code.extend([W::I32Const(2), W::I32Add, set(class, POSITION)]);
    code.extend(get(class, ITERATOR_PROJECTION, 0));
    code.extend([
        W::I32Const(KEYS),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(KEY),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, ITERATOR_PROJECTION, 0));
    code.extend([W::I32Const(VALUES), W::I32Eq, W::If(BlockType::Empty)]);
    lookup(cookie, pairs, OWNER, KEY, SCRATCH, linker, code);
    code.extend([W::Return, W::End, W::LocalGet(OWNER), W::LocalGet(KEY)]);
    lookup(cookie, pairs, OWNER, KEY, SCRATCH, linker, code);
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Servlet(Class::CookieViewEntry)),
    ));
    Ok(())
}

fn entry_value<R: Read + Seek>(
    class: u32,
    cookie: u32,
    pairs: u32,
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let key = owner + 1;
    let scratch = key + 1;
    code.extend(get(class, LIVE_COOKIE, 0));
    code.push(W::LocalSet(owner));
    code.extend(get(class, 1, 0));
    code.push(W::LocalSet(key));
    lookup(cookie, pairs, owner, key, scratch, linker, code);
    code.extend([
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(get(class, 2, 0));
    code.extend([W::Else, W::LocalGet(scratch), W::End]);
}

fn static_call<R: Read + Seek>(
    class: u32,
    owner: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(class, &method(owner, name, descriptor), false)
}

fn virtual_call<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            class,
            &method(owner.name(), name, descriptor),
            owner.is_interface(),
        )?
        .0)
}

fn method(owner: &str, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

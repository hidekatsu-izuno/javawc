//! Standard CookieManager using Java CookieStore and CookiePolicy dispatch.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, cookie::*},
        bytecode::{
            concat,
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class,
    Class::{
        CookieHandler, CookieManager, CookiePolicy, CookiePolicyImpl, CookieStore, HttpCookie,
    },
    cookie_store,
    cookie_value::mutable_list,
    cookies::{GET as HANDLER_GET, PUT as HANDLER_PUT},
    emit::{assign, cast, get, instance},
    upload::virtual_call,
};

const STORE: u32 = 0;
const POLICY: u32 = 1;
const POLICY_ARGS: &str = "(Ljava/net/URI;Ljava/net/HttpCookie;)Z";
const HEADER_ARGS: &str = "(Ljava/net/CookieManager;Ljava/net/URI;Ljava/lang/String;)V";
const POLICY_CHECK_ARGS: &str = "(Ljava/net/CookiePolicy;Ljava/net/URI;Ljava/net/HttpCookie;)Z";
pub(in crate::wasm::bytecode) const POLICIES: &[&str] =
    &["ACCEPT_ALL", "ACCEPT_NONE", "ACCEPT_ORIGINAL_SERVER"];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Construct(bool),
    GetStore,
    SetPolicy,
    Get,
    Put,
    GetDefault,
    SetDefault,
    Accept,
    PutHeader,
    CheckPolicy,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CookieManager, "<init>", "()V") => Self::Construct(false),
        (CookieManager, "<init>", "(Ljava/net/CookieStore;Ljava/net/CookiePolicy;)V") => Self::Construct(true),
        (CookieManager, "getCookieStore", "()Ljava/net/CookieStore;") => Self::GetStore,
        (CookieManager, "setCookiePolicy", "(Ljava/net/CookiePolicy;)V") => Self::SetPolicy,
        (CookieManager, "get", HANDLER_GET) => Self::Get,
        (CookieManager, "put", HANDLER_PUT) => Self::Put,
        (CookieHandler, "getDefault", "()Ljava/net/CookieHandler;") => Self::GetDefault,
        (CookieHandler, "setDefault", "(Ljava/net/CookieHandler;)V") => Self::SetDefault,
        (CookiePolicy | CookiePolicyImpl, "shouldAccept", POLICY_ARGS) => Self::Accept,
        (CookieManager, "javawcPutHeader", HEADER_ARGS) => Self::PutHeader,
        (CookieManager, "javawcCheckPolicy", POLICY_CHECK_ARGS) => Self::CheckPolicy,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::GetDefault | Self::SetDefault | Self::PutHeader | Self::CheckPolicy
        )
    }

    pub(super) fn is_internal(self) -> bool {
        matches!(self, Self::PutHeader | Self::CheckPolicy)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Construct(arguments) => construct(arguments, class, linker, code),
            Self::GetStore => code.extend(get(class, STORE, 0)),
            Self::SetPolicy => {
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                assign(class, POLICY, W::LocalGet(1), code);
            }
            Self::GetDefault | Self::SetDefault => {
                let slot = linker.object_constant(Builtin::Http(CookieHandler), "defaultHandler");
                if matches!(self, Self::SetDefault) {
                    linker.publish_shared_object(0, code);
                    let handler = instance(CookieHandler, linker);
                    code.extend([
                        W::LocalGet(0),
                        W::RefCastNullable(HeapType::Concrete(handler)),
                        W::GlobalSet(slot.index),
                    ]);
                } else {
                    code.push(W::GlobalGet(slot.index));
                }
            }
            Self::Get => return manager_get(class, linker, code),
            Self::Put => return manager_put(class, linker, code),
            Self::PutHeader => return put_header(class, linker, code),
            Self::CheckPolicy => return check_policy(linker, code),
            Self::Accept => accept(class, linker, code),
        }
        Ok(Vec::new())
    }
}

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    ordinal: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(ordinal),
        W::StructNew(instance(CookiePolicyImpl, linker)),
    ]);
}

fn construct<R: Read + Seek>(
    arguments: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    if arguments {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
    }
    code.extend([
        W::Call(linker.import(Import::NewHttpCookieStore)),
        W::RefNull(NULL_REF),
        W::StructNew(instance(Class::MemoryCookieStore, linker)),
    ]);
    if arguments {
        code.extend([W::Else, W::LocalGet(1), W::End]);
    }
    code.extend([
        W::StructSet {
            struct_type_index: class,
            field_index: STORE,
        },
        W::LocalGet(0),
        cast(class),
    ]);
    if arguments {
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
    }
    let policy = linker.object_constant(Builtin::Http(CookiePolicy), "ACCEPT_ORIGINAL_SERVER");
    code.extend([
        W::Call(linker.initialize(policy.owner)),
        W::GlobalGet(policy.index),
    ]);
    if arguments {
        code.extend([W::Else, W::LocalGet(2), W::End]);
    }
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: POLICY,
    });
}

fn validate<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let exception = linker.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(
        exception,
        W::Call(concat::word("Argument is null", linker)),
        code,
    );
    code.push(W::End);
}

fn manager_get<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ARRAY: u32 = 3;
    const LIST: u32 = 4;
    validate(linker, code);
    let find = virtual_call(
        linker,
        CookieStore.name(),
        "get",
        "(Ljava/net/URI;)Ljava/util/List;",
        true,
    )?;
    let to_array = virtual_call(
        linker,
        "java/util/Collection",
        "toArray",
        "()[Ljava/lang/Object;",
        true,
    )?;
    let map = static_call(
        class,
        "java/util/Collections",
        "singletonMap",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;",
        linker,
    )?;
    code.extend(get(class, STORE, 0));
    code.extend([
        W::LocalGet(1),
        W::Call(find),
        W::Call(to_array),
        W::LocalSet(ARRAY),
    ]);
    let order = if linker.classes.target_release() <= 11 {
        SELECT_LEGACY
    } else {
        SELECT
    };
    cookie_store::select(order, 1, None, Some(ARRAY), linker, code);
    code.push(W::LocalSet(ARRAY));
    if order == SELECT_LEGACY {
        code.push(W::If(BlockType::Empty));
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(concat::word("Comparison method violates its general contract!", linker)),
            code,
        );
        code.push(W::End);
    } else {
        code.push(W::Drop);
    }
    code.push(W::Call(concat::word("Cookie", linker)));
    mutable_list(ARRAY, LIST, class, linker, code)?;
    code.push(W::Call(map));
    Ok(vec![PAYLOAD; 2])
}

fn manager_put<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRIES: u32 = 3;
    const ENTRY: u32 = 4;
    const KEY: u32 = 5;
    const VALUES: u32 = 6;
    validate(linker, code);
    let entries = virtual_call(
        linker,
        "java/util/Map",
        "entrySet",
        "()Ljava/util/Set;",
        true,
    )?;
    let key = virtual_call(
        linker,
        "java/util/Map$Entry",
        "getKey",
        "()Ljava/lang/Object;",
        true,
    )?;
    let value = virtual_call(
        linker,
        "java/util/Map$Entry",
        "getValue",
        "()Ljava/lang/Object;",
        true,
    )?;
    let equals = virtual_call(
        linker,
        "java/lang/String",
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        false,
    )?;
    let iterator = virtual_call(
        linker,
        "java/util/Collection",
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?;
    let header = static_call(
        class,
        CookieManager.name(),
        "javawcPutHeader",
        HEADER_ARGS,
        linker,
    )?;
    let string = linker.runtime_string();
    code.extend([
        W::LocalGet(2),
        W::Call(entries),
        W::Call(iterator),
        W::LocalSet(ENTRIES),
    ]);
    iterate(ENTRIES, linker, code)?;
    code.extend([W::LocalTee(ENTRY), W::Call(key)]);
    linker.checked_cast(string, KEY, code);
    code.extend([W::LocalTee(KEY), W::RefIsNull, W::BrIf(0)]);
    for name in ["Set-Cookie", "Set-Cookie2"] {
        code.extend([
            W::LocalGet(KEY),
            W::Call(concat::word(name, linker)),
            W::Call(equals),
        ]);
    }
    code.extend([
        W::I32Or,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(ENTRY),
        W::Call(value),
        W::Call(iterator),
        W::LocalSet(VALUES),
    ]);
    iterate(VALUES, linker, code)?;
    code.extend([
        W::LocalSet(KEY),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(KEY),
        W::Call(header),
        W::Br(0),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD; 4])
}

fn put_header<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 3;
    const COOKIE: u32 = 4;
    let parse = static_call(
        class,
        HttpCookie.name(),
        "parse",
        "(Ljava/lang/String;)Ljava/util/List;",
        linker,
    )?;
    let check = static_call(
        class,
        CookieManager.name(),
        "javawcCheckPolicy",
        POLICY_CHECK_ARGS,
        linker,
    )?;
    let add = virtual_call(
        linker,
        CookieStore.name(),
        "add",
        "(Ljava/net/URI;Ljava/net/HttpCookie;)V",
        true,
    )?;
    let iterator = virtual_call(
        linker,
        "java/util/Collection",
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?;
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(2),
        W::Call(parse),
        W::Call(iterator),
        W::LocalSet(ITER),
    ]);
    iterate(ITER, linker, code)?;
    code.push(W::LocalSet(COOKIE));
    cookie_store::select(PREPARE, 1, Some(COOKIE), None, linker, code);
    code.extend([W::Drop, W::I32Eqz, W::BrIf(0)]);
    code.extend(get(class, POLICY, 0));
    code.extend([
        W::LocalGet(1),
        W::LocalGet(COOKIE),
        W::Call(check),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    code.extend(get(class, STORE, 0));
    code.extend([
        W::LocalGet(1),
        W::LocalGet(COOKIE),
        W::Call(add),
        W::Br(0),
        W::End,
        W::End,
        W::Return,
    ]);
    exceptions::close_catch(code);
    rethrow_unless(2, Builtin::IllegalArgumentException, linker, code);
    Ok(vec![PAYLOAD; 2])
}

fn check_policy<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let accept = virtual_call(
        linker,
        CookiePolicy.name(),
        "shouldAccept",
        POLICY_ARGS,
        true,
    )?;
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(accept),
        W::Return,
    ]);
    exceptions::close_catch(code);
    rethrow_unless(0, Builtin::Exception, linker, code);
    code.push(W::I32Const(0));
    Ok(Vec::new())
}

fn rethrow_unless<R: Read + Seek>(
    local: u32,
    exception: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(exception);
    code.extend([
        W::LocalTee(local),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Throw(TAG),
        W::End,
    ]);
}

fn accept<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(get(class, 0, 0));
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, 0, 0));
    code.extend([
        W::I32Const(1),
        W::I32Eq,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Or,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    cookie_store::select(POLICY_MATCH, 1, Some(2), None, linker, code);
    code.push(W::Drop);
}

fn iterate<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let next = virtual_call(
        linker,
        "java/util/Iterator",
        "next",
        "()Ljava/lang/Object;",
        true,
    )?;
    let has_next = virtual_call(linker, "java/util/Iterator", "hasNext", "()Z", true)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(local),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(local),
        W::Call(next),
    ]);
    Ok(())
}

fn static_call<R: Read + Seek>(
    caller: u32,
    class: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        caller,
        &MethodRef {
            class: class.into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

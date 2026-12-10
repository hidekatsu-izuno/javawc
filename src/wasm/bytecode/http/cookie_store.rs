//! Java CookieStore operations over the runtime's in-memory store.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, cookie::*},
        bytecode::{
            arrays::ARRAY_HEAP,
            collections::snapshot_list,
            concat,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{
    Class,
    Class::{CookieStore, MemoryCookieStore},
    cookie_value::{STRUCT_HEAP, mutable_list},
    emit::{assign, empty_array, get},
    upload::virtual_call,
};

const BACKING: u32 = 1;
pub(super) const FIELDS: &[ValType] = &[ValType::Ref(RefType::EXTERNREF), PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Add,
    Get,
    GetAll,
    GetUris,
    Remove,
    Clear,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CookieStore | MemoryCookieStore, "add", "(Ljava/net/URI;Ljava/net/HttpCookie;)V") => Self::Add,
        (CookieStore | MemoryCookieStore, "get", "(Ljava/net/URI;)Ljava/util/List;") => Self::Get,
        (CookieStore | MemoryCookieStore, "getCookies", "()Ljava/util/List;") => Self::GetAll,
        (CookieStore | MemoryCookieStore, "getURIs", "()Ljava/util/List;") => Self::GetUris,
        (CookieStore | MemoryCookieStore, "remove", "(Ljava/net/URI;Ljava/net/HttpCookie;)Z") => Self::Remove,
        (CookieStore | MemoryCookieStore, "removeAll", "()Z") => Self::Clear,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let op = match self {
            Self::Add => ADD,
            Self::Get => GET,
            Self::GetAll => GET_ALL,
            Self::GetUris => GET_URIS,
            Self::Remove => REMOVE,
            Self::Clear => CLEAR,
        };
        if matches!(self, Self::Add | Self::Remove) {
            required(2, "cookie is null", linker, code);
        } else if matches!(self, Self::Get) {
            required(1, "uri is null", linker, code);
        }
        let uri = if matches!(self, Self::Add | Self::Get) {
            W::LocalGet(1)
        } else {
            W::RefNull(STRUCT_HEAP)
        };
        let cookie = if matches!(self, Self::Add | Self::Remove) {
            W::LocalGet(2)
        } else {
            W::RefNull(STRUCT_HEAP)
        };
        let returns_list = matches!(self, Self::Get | Self::GetAll | Self::GetUris);
        let call = |linker: &mut Linker<R>, code: &mut Vec<W<'static>>| -> Result<()> {
            code.push(W::I32Const(op));
            code.extend(get(class, 0, 0));
            code.extend([
                uri,
                W::RefCastNullable(STRUCT_HEAP),
                cookie,
                W::RefCastNullable(STRUCT_HEAP),
            ]);
            code.push(if returns_list {
                empty_array(linker.classes.load("[Ljava/lang/Object;")?)
            } else {
                W::RefNull(ARRAY_HEAP)
            });
            if matches!(self, Self::GetUris) {
                code.extend([W::Call(concat::word("", linker)), W::RefNull(NULL_REF)]);
                code.push(W::StructNew(super::emit::instance(Class::Uri, linker)));
            } else {
                code.push(W::RefNull(STRUCT_HEAP));
            }
            code.push(W::Call(linker.import(Import::HttpCookieStoreOperation)));
            Ok(())
        };
        let result = match self {
            Self::Add | Self::Remove => 3,
            Self::Get => 2,
            _ => 1,
        };
        let changed = result + 1;
        let backing = result + 2;
        let members = result + 3;
        call(linker, code)?;
        code.extend([W::LocalSet(result), W::LocalSet(changed)]);

        match self {
            Self::GetAll => {
                code.extend(get(class, BACKING, 0));
                code.extend([W::LocalTee(backing), W::RefIsNull, W::If(BlockType::Empty)]);
                mutable_list(result, backing, class, linker, code)?;
                code.push(W::Drop);
                assign(class, BACKING, W::LocalGet(backing), code);
                code.extend([W::Else, W::LocalGet(changed), W::If(BlockType::Empty)]);
                refresh(backing, linker, code, |_, code| {
                    code.push(W::LocalGet(result));
                    Ok(())
                })?;
                code.extend([W::End, W::End]);
                let wrap = linker.call(
                    class,
                    &MethodRef {
                        class: "java/util/Collections".into(),
                        name: "unmodifiableList".into(),
                        descriptor: "(Ljava/util/List;)Ljava/util/List;".into(),
                    },
                    false,
                )?;
                code.extend([W::LocalGet(backing), W::Call(wrap)]);
            }
            _ => {
                if !matches!(self, Self::GetUris) {
                    code.push(W::LocalGet(changed));
                    code.extend(get(class, BACKING, 0));
                    code.extend([
                        W::LocalTee(backing),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::I32And,
                        W::If(BlockType::Empty),
                    ]);
                    refresh(backing, linker, code, |linker, code| {
                        members_array(class, members, linker, code)
                    })?;
                    code.push(W::End);
                }
                if returns_list {
                    snapshot_list(linker, code, |_, code| {
                        code.push(W::LocalGet(result));
                        Ok(())
                    })?;
                } else if !matches!(self, Self::Add) {
                    code.push(W::LocalGet(changed));
                }
            }
        }
        Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
    }
}

fn members_array<R: Read + Seek>(
    class: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    code.push(W::I32Const(MEMBERS));
    code.extend(get(class, 0, 0));
    code.extend([
        W::RefNull(STRUCT_HEAP),
        W::RefNull(STRUCT_HEAP),
        empty_array(array),
        W::RefNull(STRUCT_HEAP),
        W::Call(linker.import(Import::HttpCookieStoreOperation)),
        W::LocalSet(result),
        W::Drop,
        W::LocalGet(result),
    ]);
    Ok(())
}

fn refresh<R: Read + Seek>(
    backing: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    elements: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    let clear = virtual_call(linker, "java/util/ArrayList", "clear", "()V", false)?;
    let add = virtual_call(
        linker,
        "java/util/ArrayList",
        "addAll",
        "(Ljava/util/Collection;)Z",
        false,
    )?;
    code.extend([W::LocalGet(backing), W::Call(clear), W::LocalGet(backing)]);
    snapshot_list(linker, code, elements)?;
    code.extend([W::Call(add), W::Drop]);
    Ok(())
}

fn required<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let class = linker.exception(Builtin::NullPointerException);
    exceptions::throw_new_with_message(class, W::Call(concat::word(message, linker)), code);
    code.push(W::End);
}

/// Calls URI and cookie selection helpers that do not need an in-memory store.
pub(super) fn select<R: Read + Seek>(
    op: i32,
    uri: u32,
    cookie: Option<u32>,
    array: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(op),
        W::RefNull(HeapType::EXTERN),
        W::LocalGet(uri),
        W::RefCastNullable(STRUCT_HEAP),
    ]);
    if let Some(cookie) = cookie {
        code.extend([W::LocalGet(cookie), W::RefCastNullable(STRUCT_HEAP)]);
    } else {
        code.push(W::RefNull(STRUCT_HEAP));
    }
    if let Some(array) = array {
        code.extend([
            W::LocalGet(array),
            W::RefCastNullable(ARRAY_HEAP),
            W::Call(concat::word("", linker)),
            W::RefCastNullable(STRUCT_HEAP),
        ]);
    } else {
        code.extend([W::RefNull(ARRAY_HEAP), W::RefNull(STRUCT_HEAP)]);
    }
    code.push(W::Call(linker.import(Import::HttpCookieStoreOperation)));
}

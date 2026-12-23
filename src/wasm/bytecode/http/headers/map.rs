//! Read-only headers map backed by regular Java collection views.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            collections::{Class as Collection, snapshot_list},
            concat,
            exceptions::{Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
    },
};

use super::super::{
    Class::*,
    emit::{cast, empty_array, get, instance, nonnull},
    upload::virtual_call,
};
use super::{Class, factory::new_collection};

const MAP: &str = "java/util/Map";
const COLLECTION: &str = "java/util/Collection";
const OBJECT: &str = "()Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const HAS: &str = "(Ljava/lang/Object;)Z";
const TWO: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const SET_RESULT: &str = "()Ljava/util/Set;";
const ITERATOR: &str = "()Ljava/util/Iterator;";
const DELEGATE: u32 = 0;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Lookup(bool),
    Delegate(&'static str, &'static str, &'static str),
    View(bool),
    KeyContains,
    EntryContains,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (HeaderMap, "get", GET) => Self::Lookup(false),
        (HeaderMap, "containsKey", HAS) => Self::Lookup(true),
        (HeaderMap, "size", "()I") => Self::Delegate(MAP, "size", "()I"),
        (HeaderMap, "containsValue", HAS) => Self::Delegate(MAP, "containsValue", HAS),
        (HeaderMap, "values", "()Ljava/util/Collection;") => Self::Delegate(MAP, "values", "()Ljava/util/Collection;"),
        (HeaderMap, "keySet", SET_RESULT) => Self::View(false),
        (HeaderMap, "entrySet", SET_RESULT) => Self::View(true),
        (HeaderKeySet | HeaderEntrySet, "size", "()I") => Self::Delegate(COLLECTION, "size", "()I"),
        (HeaderKeySet | HeaderEntrySet, "iterator", ITERATOR) => Self::Delegate(COLLECTION, "iterator", ITERATOR),
        (HeaderKeySet, "contains", HAS) => Self::KeyContains,
        (HeaderEntrySet, "contains", HAS) => Self::EntryContains,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Lookup(contains) => {
                nonnull(1, linker, code);
                // HttpHeaderEntries already groups and sorts names with the target
                // JDK's case ordering. Search that immutable array directly so a
                // lookup neither scans the original pairs nor copies the key.
                const ENTRIES: u32 = 2;
                const LOW: u32 = 3;
                const HIGH: u32 = 4;
                const MID: u32 = 5;
                const CMP: u32 = 6;
                let objects = linker.classes.load("[Ljava/lang/Object;")?;
                let compare = virtual_call(
                    linker,
                    "java/lang/String",
                    "compareToIgnoreCase",
                    "(Ljava/lang/String;)I",
                    false,
                )?;
                code.push(W::LocalGet(1));
                let string = linker.runtime_string();
                linker.checked_cast(string, 1, code);
                code.push(W::Drop);
                code.extend(get(class, 1, 0));
                code.extend([
                    W::LocalTee(ENTRIES),
                    cast(objects),
                    W::ArrayLen,
                    W::I32Const(1),
                    W::I32ShrU,
                    W::LocalSet(HIGH),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(LOW),
                    W::LocalGet(HIGH),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(ENTRIES),
                    cast(objects),
                    W::LocalGet(LOW),
                    W::LocalGet(HIGH),
                    W::I32Add,
                    W::I32Const(1),
                    W::I32ShrU,
                    W::LocalTee(MID),
                    W::I32Const(1),
                    W::I32Shl,
                    W::ArrayGet(objects),
                    W::LocalGet(1),
                    W::Call(compare),
                    W::LocalTee(CMP),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                if contains {
                    code.push(W::I32Const(1));
                } else {
                    code.extend([
                        W::LocalGet(ENTRIES),
                        cast(objects),
                        W::LocalGet(MID),
                        W::I32Const(1),
                        W::I32Shl,
                        W::I32Const(1),
                        W::I32Add,
                        W::ArrayGet(objects),
                    ]);
                }
                code.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(CMP),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(MID),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(LOW),
                    W::Else,
                    W::LocalGet(MID),
                    W::LocalSet(HIGH),
                    W::End,
                    W::Br(0),
                    W::End,
                    W::End,
                    if contains {
                        W::I32Const(0)
                    } else {
                        W::RefNull(NULL_REF)
                    },
                ]);
                return Ok(vec![
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                ]);
            }
            Self::Delegate(owner, name, desc) => {
                code.extend(get(class, DELEGATE, 0));
                code.extend((1..=linker.signature(desc)?.params.len() as u32).map(W::LocalGet));
                code.push(W::Call(virtual_call(linker, owner, name, desc, true)?));
            }
            Self::View(entry) => {
                let (method, view) = if entry {
                    ("entrySet", HeaderEntrySet)
                } else {
                    ("keySet", HeaderKeySet)
                };
                code.extend(get(class, DELEGATE, 0));
                code.extend([
                    W::Call(virtual_call(linker, MAP, method, SET_RESULT, true)?),
                    W::LocalGet(0),
                    W::StructNew(instance(view, linker)),
                ]);
            }
            Self::KeyContains => {
                code.extend(get(class, 1, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(linker, MAP, "containsKey", HAS, true)?),
                ]);
            }
            Self::EntryContains => {
                let entry = linker.classes.load(Collection::MapEntry.name())?;
                code.push(W::LocalGet(1));
                linker.type_test(entry, code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                let key =
                    virtual_call(linker, Collection::MapEntry.name(), "getKey", OBJECT, true)?;
                let value = virtual_call(
                    linker,
                    Collection::MapEntry.name(),
                    "getValue",
                    OBJECT,
                    true,
                )?;
                let equals = virtual_call(linker, "java/lang/Object", "equals", HAS, false)?;
                code.extend(get(class, 1, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(key),
                    W::Call(virtual_call(linker, MAP, "get", GET, true)?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(value),
                    W::Call(equals),
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

pub(super) fn view<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RESULT: u32 = 1;
    const BACKING: u32 = 2;
    const ENTRIES: u32 = 3;
    const INDEX: u32 = 4;
    const VIEW: u32 = 1;
    let wrapper = linker.call(
        class,
        &MethodRef {
            class: Collection::Collections.name().into(),
            name: "unmodifiableMap".into(),
            descriptor: "(Ljava/util/Map;)Ljava/util/Map;".into(),
        },
        false,
    )?;
    let (map, constructor) = new_collection(class, Collection::LinkedHashMap, linker)?;
    let put = virtual_call(linker, MAP, "put", TWO, true)?;
    let pairs = linker.classes.load("[[C")?;
    let chars = linker.classes.load("[C")?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let string = linker.runtime_string();
    let list = linker.builtin_instance(Builtin::Collections(Collection::ImmutableList));
    let release = i32::from(linker.classes.target_release());
    let map_view = instance(HeaderMap, linker);
    let empty = crate::wasm::bytecode::instant::static_call(
        class,
        Builtin::Collections(Collection::Map),
        "of",
        "()Ljava/util/Map;",
        linker,
    )?;
    code.extend(get(class, VIEW, 0));
    // The cache initially contains sorted name/list references for
    // HttpHeaders.of, or null for transport headers. Both become a map.
    code.extend([
        W::LocalTee(RESULT),
        W::RefIsNull,
        W::LocalGet(RESULT),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(objects)),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    code.extend(get(class, 0, 0));
    code.extend([
        cast(pairs),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(empty),
        W::Return,
        W::End,
        W::StructNewDefault(map),
        W::LocalTee(BACKING),
        W::Call(constructor),
        W::LocalGet(RESULT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(get(class, 0, 0));
    code.extend([
        cast(pairs),
        empty_array(chars),
        empty_array(objects),
        W::Call(concat::word("", linker)),
        cast(string),
    ]);
    snapshot_list(linker, code, |_, code| {
        code.push(empty_array(objects));
        Ok(())
    })?;
    code.extend([
        cast(list),
        W::I32Const(release),
        W::Call(linker.import(Import::HttpHeaderEntries)),
        W::Else,
        W::LocalGet(RESULT),
        W::End,
        W::LocalSet(ENTRIES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ENTRIES),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(BACKING),
        W::LocalGet(ENTRIES),
        cast(objects),
        W::LocalGet(INDEX),
        W::ArrayGet(objects),
        W::LocalGet(ENTRIES),
        cast(objects),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(objects),
        W::Call(put),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    // CookieHandler may use the unmodifiable view from another Wasm image.
    // Its two delegates are accessed directly, bypassing call boundaries.
    linker.publish_shared_object(BACKING, code);
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(BACKING)]);
    code.push(W::LocalGet(ENTRIES));
    code.extend([W::StructNew(map_view), W::LocalTee(RESULT)]);
    linker.publish_shared_object(RESULT, code);
    code.extend([
        W::Call(wrapper),
        W::LocalTee(RESULT),
        W::StructSet {
            struct_type_index: class,
            field_index: VIEW,
        },
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

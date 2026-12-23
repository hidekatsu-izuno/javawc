//! Copy input header entries and invoke filters in the Java store.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            collections::{self, Class as Collection},
            concat,
            exceptions::{self, Builtin, PAYLOAD},
            link::Linker,
            standard,
        },
    },
};

use super::super::{
    emit::{cast, empty_array, nonnull},
    upload::virtual_call,
};

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP_ITERATOR: u32 = 2;
    const BUILDER: u32 = 3;
    const ENTRY: u32 = 4;
    const NAME: u32 = 5;
    const VALUE_ITERATOR: u32 = 6;
    const ACCEPTED: u32 = 7;
    const VALUE: u32 = 8;
    const VIEW: u32 = 9;
    const STRINGS: u32 = 10;

    nonnull(0, linker, code);
    nonnull(1, linker, code);
    let chars = linker.classes.load("[C")?;
    let pairs = linker.classes.load("[[C")?;
    let string = linker.runtime_string();
    let release = i32::from(linker.classes.target_release());
    let entries = virtual_call(
        linker,
        "java/util/Map",
        "entrySet",
        "()Ljava/util/Set;",
        true,
    )?;
    let iterator = virtual_call(
        linker,
        "java/util/Collection",
        "iterator",
        "()Ljava/util/Iterator;",
        true,
    )?;
    let has_next = virtual_call(linker, "java/util/Iterator", "hasNext", "()Z", true)?;
    let next = virtual_call(
        linker,
        "java/util/Iterator",
        "next",
        "()Ljava/lang/Object;",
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
    let trim = virtual_call(
        linker,
        "java/lang/String",
        "trim",
        "()Ljava/lang/String;",
        false,
    )?;
    let test = virtual_call(
        linker,
        "java/util/function/BiPredicate",
        "test",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
        true,
    )?;
    let add = virtual_call(
        linker,
        "java/util/ArrayList",
        "add",
        "(Ljava/lang/Object;)Z",
        false,
    )?;
    let array = virtual_call(
        linker,
        "java/util/ArrayList",
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        false,
    )?;
    let entry_class = linker.classes.load(Collection::MapEntry.name())?;
    let list_class = linker.classes.load(Collection::List.name())?;
    let (list, constructor) = new_collection(class, Collection::ArrayList, linker)?;
    let illegal = linker.exception(Builtin::IllegalArgumentException);
    // The transport needs UTF-16 pairs, while the public view must retain
    // the exact trimmed Java strings passed to the predicate.
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    code.extend([
        W::I32Const(release),
        W::Call(linker.import(Import::NewHttpHeaders)),
        W::LocalSet(BUILDER),
        W::LocalGet(0),
        W::Call(entries),
        W::Call(iterator),
        W::LocalSet(MAP_ITERATOR),
    ]);
    iterate(MAP_ITERATOR, has_next, next, code);
    linker.checked_cast(entry_class, ENTRY, code);
    code.push(W::LocalSet(ENTRY));
    nonnull(ENTRY, linker, code);
    code.extend([W::LocalGet(ENTRY), W::Call(key)]);
    trim_string(NAME, string, trim, linker, code);
    code.extend(standard::text(NAME, string, chars));
    code.extend([W::ArrayLen, W::I32Eqz, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(illegal, W::Call(concat::word("empty key", linker)), code);
    code.extend([W::End, W::LocalGet(ENTRY), W::Call(value)]);
    linker.checked_cast(list_class, VALUE_ITERATOR, code);
    code.push(W::LocalSet(VALUE_ITERATOR));
    nonnull(VALUE_ITERATOR, linker, code);
    code.extend([
        W::LocalGet(VALUE_ITERATOR),
        W::Call(iterator),
        W::LocalSet(VALUE_ITERATOR),
        W::StructNewDefault(list),
        W::LocalTee(ACCEPTED),
        W::Call(constructor),
        W::StructNewDefault(list),
        W::LocalTee(STRINGS),
        W::Call(constructor),
    ]);
    iterate(VALUE_ITERATOR, has_next, next, code);
    trim_string(VALUE, string, trim, linker, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(NAME),
        W::LocalGet(VALUE),
        W::Call(test),
        W::If(BlockType::Empty),
        W::LocalGet(STRINGS),
        W::LocalGet(VALUE),
        W::Call(add),
        W::Drop,
        W::LocalGet(ACCEPTED),
    ]);
    code.extend(standard::text(VALUE, string, chars));
    code.extend([
        W::Call(add),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BUILDER),
        W::RefAsNonNull,
    ]);
    code.extend(standard::text(NAME, string, chars));
    code.extend([
        W::LocalGet(ACCEPTED),
        empty_array(pairs),
        W::Call(array),
        W::LocalTee(VALUE),
        cast(pairs),
        W::Call(linker.import(Import::AddHttpHeaderValues)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("duplicate key: ", linker)),
        W::LocalGet(NAME),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(VALUE),
    ]);
    exceptions::throw_new_with_message(illegal, W::LocalGet(VALUE), code);
    code.extend([
        W::End,
        W::LocalGet(VALUE),
        cast(pairs),
        W::ArrayLen,
        W::If(BlockType::Empty),
        W::LocalGet(VIEW),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(list),
        W::LocalTee(VIEW),
        W::Call(constructor),
        W::End,
        W::LocalGet(VIEW),
        W::LocalGet(NAME),
        W::Call(add),
        W::Drop,
        W::LocalGet(VIEW),
    ]);
    collections::snapshot_list(linker, code, |_, code| {
        code.extend([W::LocalGet(STRINGS), empty_array(objects), W::Call(array)]);
        Ok(())
    })?;
    code.extend([
        W::Call(add),
        W::Drop,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(VIEW),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(BUILDER),
        W::RefAsNonNull,
        W::LocalGet(VIEW),
        empty_array(objects),
        W::Call(array),
        cast(objects),
        W::Call(linker.import(Import::HttpHeaderSnapshot)),
        W::LocalSet(VIEW),
        W::End,
        W::LocalGet(BUILDER),
        W::RefAsNonNull,
        empty_array(pairs),
        empty_array(chars),
        W::Call(linker.import(Import::FinishHttpHeaders)),
    ]);
    super::wrap_pairs(VALUE, linker, code)?;
    code.extend([
        W::LocalSet(VALUE),
        W::LocalGet(VIEW),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        cast(class),
        W::LocalGet(VIEW),
        W::StructSet {
            struct_type_index: class,
            field_index: 1,
        },
        W::End,
        W::LocalGet(VALUE),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::Ref(RefType::EXTERNREF),
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(in crate::wasm::bytecode) fn new_collection<R: Read + Seek>(
    caller: u32,
    class: Collection,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let implementation = linker.builtin_instance(Builtin::Collections(class));
    let constructor = linker
        .construct(
            caller,
            &MethodRef {
                class: class.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            implementation,
            implementation,
        )?
        .expect("collection constructor");
    Ok((implementation, constructor))
}

fn iterate(local: u32, has_next: u32, next: u32, code: &mut Vec<W<'static>>) {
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
}

fn trim_string<R: Read + Seek>(
    local: u32,
    string: u32,
    trim: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    linker.checked_cast(string, local, code);
    code.push(W::LocalSet(local));
    nonnull(local, linker, code);
    code.extend([W::LocalGet(local), W::Call(trim), W::LocalSet(local)]);
}

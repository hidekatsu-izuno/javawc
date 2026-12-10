//! Servlet response trailer suppliers execute as ordinary Java callbacks.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::Import,
        bytecode::{
            Body, Signature, Value, collections,
            documents::virtual_call,
            exceptions::{self, Builtin, PAYLOAD},
            link::Linker,
        },
    },
};

use super::{emit::get, parameters::nullable_text};

pub(super) const SET: &str = "(Ljava/util/function/Supplier;)V";
pub(super) const GET: &str = "()Ljava/util/function/Supplier;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    DefaultSet,
    Get,
    Set,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        match self {
            Self::DefaultSet => {}
            Self::Get => {
                code.extend(get(class, 0, 0));
                code.push(W::Call(linker.import(Import::ServletGetResponseTrailers)));
            }
            Self::Set => {
                code.extend(get(class, 0, 0));
                code.extend([
                    W::LocalGet(1),
                    W::RefFunc(linker.servlet_trailer_supplier()),
                    W::Call(linker.import(Import::ServletSetResponseTrailers)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalStateException),
                ));
                code.push(W::End);
            }
        }
    }
}

pub(in crate::wasm::bytecode) fn supplier<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const MAP: u32 = 2;
    const ITERATOR: u32 = 3;
    const ENTRY: u32 = 4;
    const KEY: u32 = 5;
    const VALUE: u32 = 6;
    let supply = MethodRef {
        class: "java/util/function/Supplier".into(),
        name: "get".into(),
        descriptor: "()Ljava/lang/Object;".into(),
    };
    let supplier = linker.classes.load(&supply.class)?;
    let supply = linker.virtual_call(0, &supply, true)?.0;
    let mut call = |owner, method, descriptor| {
        virtual_call(Builtin::Collections(owner), method, descriptor, linker)
    };
    use collections::Class;
    let entries = call(Class::Map, "entrySet", "()Ljava/util/Set;")?;
    let iterate = call(Class::Set, "iterator", "()Ljava/util/Iterator;")?;
    let has_next = call(Class::Iterator, "hasNext", "()Z")?;
    let next = call(Class::Iterator, "next", "()Ljava/lang/Object;")?;
    let key = call(Class::MapEntry, "getKey", "()Ljava/lang/Object;")?;
    let value = call(Class::MapEntry, "getValue", "()Ljava/lang/Object;")?;
    let map = linker
        .classes
        .load_builtin(Builtin::Collections(Class::Map));
    let entry = linker
        .classes
        .load_builtin(Builtin::Collections(Class::MapEntry));
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let mut code = vec![
        W::LocalGet(1),
        W::Call(supply),
        W::LocalTee(MAP),
        W::RefIsNull,
    ];
    code.extend([W::If(BlockType::Empty), W::Return, W::End, W::LocalGet(MAP)]);
    linker.checked_cast(map, MAP, &mut code);
    code.extend([
        W::Call(entries),
        W::Call(iterate),
        W::LocalSet(ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITERATOR),
        W::Call(next),
        W::LocalTee(ENTRY),
    ]);
    linker.checked_cast(entry, ENTRY, &mut code);
    code.extend([W::Call(key), W::LocalTee(KEY)]);
    linker.checked_cast(string, KEY, &mut code);
    code.extend([
        W::LocalSet(KEY),
        W::LocalGet(ENTRY),
        W::Call(value),
        W::LocalTee(VALUE),
    ]);
    linker.checked_cast(string, VALUE, &mut code);
    code.extend([W::LocalSet(VALUE), W::LocalGet(0)]);
    nullable_text(KEY, string, chars, &mut code);
    nullable_text(VALUE, string, chars, &mut code);
    code.extend([
        W::Call(linker.import(Import::ServletResponseTrailerEntry)),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Long, Value::Ref(supplier)],
            result: None,
        },
        Body::new([PAYLOAD; 5], code),
    ))
}

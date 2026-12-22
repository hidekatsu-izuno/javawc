//! Registration and class-name monitors for parallel-capable class loaders.

use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    Body,
    classes::{Classes, OBJECT},
    documents,
    reflection::CLASS_ID,
};

use super::{
    Builtin, LOADER_LOCKS, LOADER_PARALLEL, Linker, PAYLOAD, class_map_call, ensure_class_map,
    exceptions, loader_method,
};

const LOADING_LOCK: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const REGISTRATION: &str = "registerAsParallelCapable";

pub(in crate::wasm::bytecode) fn is_registration(method: &MethodRef) -> bool {
    method.name == REGISTRATION && method.descriptor == "()Z"
}

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(linker.loader_parallel_status()),
        W::StructSet {
            struct_type_index: class,
            field_index: LOADER_PARALLEL,
        },
    ]);
}

pub(in crate::wasm::bytecode) fn status<R: Read + Seek>(
    classes: &Classes<R>,
    flags: &BTreeMap<u32, u32>,
) -> Body {
    let mirror = classes.loaded(Builtin::Class.name()).expect("class mirror");
    let mut code = Vec::new();
    documents::field(mirror, CLASS_ID, 0, &mut code);
    code.push(W::LocalSet(1));
    for builtin in [
        Builtin::ClassLoader,
        Builtin::SecureClassLoader,
        Builtin::UrlClassLoader,
        Builtin::FactoryUrlClassLoader,
        Builtin::ArchiveClassLoader,
        Builtin::LayerClassLoader,
        Builtin::BootClassLoader,
        Builtin::BootJarUrlClassLoader,
    ] {
        if let Some(id) = classes.loaded(builtin.name()) {
            match_id(id, [W::I32Const(1)], &mut code);
        }
    }
    for (&id, &flag) in flags {
        match_id(id, [W::GlobalGet(flag)], &mut code);
    }
    code.extend([W::I32Const(0), W::End]);
    Body::new([ValType::I32], code)
}

fn match_id(id: u32, result: [W<'static>; 1], code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::I32Const(id as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(result);
    code.extend([W::Return, W::End]);
}

pub(in crate::wasm::bytecode) fn register<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
) -> Body {
    let base = linker.classes.load_builtin(Builtin::ClassLoader);
    let mut code = Vec::new();
    if caller == base {
        code.push(W::I32Const(1));
    } else if linker.classes.is_subclass(caller, base) {
        let parent = linker.classes.parent(caller).expect("loader superclass");
        let flag = linker.loader_parallel_flag(caller);
        code.extend([
            W::Call(linker.class_mirror(parent).1),
            W::Call(linker.loader_parallel_status()),
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::GlobalSet(flag),
            W::End,
            W::GlobalGet(flag),
        ]);
    } else {
        let error = if linker.classes.target_release() == 8 {
            Builtin::ClassCastException
        } else {
            Builtin::IllegalCallerException
        };
        code.extend(exceptions::throw_new(linker.exception(error)));
    }
    code.push(W::End);
    Body::new([], code)
}

pub(in crate::wasm::bytecode) fn monitor<R: Read + Seek>(
    class: u32,
    name: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    Ok(vec![
        W::LocalGet(0),
        W::LocalGet(name),
        W::Call(loader_method(
            linker,
            class,
            "getClassLoadingLock",
            LOADING_LOCK,
        )?),
    ])
}

pub(super) fn lock<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP: u32 = 2;
    const LOCK: u32 = 3;
    let get = class_map_call(linker, "get", "(Ljava/lang/Object;)Ljava/lang/Object;")?;
    let put = class_map_call(
        linker,
        "putIfAbsent",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
    )?;
    documents::field(class, LOADER_PARALLEL, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    documents::nonnull(1, linker, code);
    ensure_class_map(LOADER_LOCKS, MAP, linker, code)?;
    code.extend([
        W::LocalGet(MAP),
        W::LocalGet(1),
        W::Call(get),
        W::LocalTee(LOCK),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(LOCK),
        W::Return,
        W::End,
        W::LocalGet(MAP),
        W::LocalGet(1),
        W::StructNewDefault(OBJECT),
        W::LocalTee(LOCK),
        W::Call(put),
        W::LocalTee(MAP),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(LOCK),
        W::Else,
        W::LocalGet(MAP),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

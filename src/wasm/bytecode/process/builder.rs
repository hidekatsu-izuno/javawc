//! ProcessBuilder command and environment backed by ordinary Java collections.

use super::*;
use wasm_encoder::{BlockType, HeapType};

use crate::java::classfile::MethodRef;
use crate::wasm::{
    archive_runtime::{Import, process as abi},
    bytecode::{
        arrays::ARRAY_HEAP,
        collections,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, TAG},
        link::NULL_REF,
        standard, streams,
    },
};

const COMMAND: u32 = 0;
pub(super) const ENVIRONMENT: u32 = 1;
const DIRECTORY: u32 = 2;
const OBJECTS: &str = "[Ljava/lang/Object;";
const STRINGS: &str = "[Ljava/lang/String;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const MAP_CLASS: Builtin = Builtin::Collections(collections::Class::Map);
const MAP_IMPL: Builtin = Builtin::Collections(collections::Class::HashMap);
const LIST_CLASS: Builtin = Builtin::Collections(collections::Class::List);
const LIST_IMPL: Builtin = Builtin::Collections(collections::Class::ArrayList);

pub(super) fn command<R: Read + Seek>(
    class: u32,
    list: bool,
    init: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let locals = if list {
        put(class, COMMAND, [W::LocalGet(1)], code);
        vec![]
    } else {
        let array_list = linker.builtin_instance(LIST_IMPL);
        let constructor = constructor(array_list, LIST_IMPL, "(Ljava/util/Collection;)V", linker)?;
        let arrays = Builtin::Streams(streams::Class::Arrays);
        let as_list = linker.call(
            class,
            &MethodRef {
                class: arrays.name().into(),
                name: "asList".into(),
                descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
            },
            false,
        )?;
        code.extend([
            W::StructNewDefault(array_list),
            W::LocalTee(2),
            W::LocalGet(1),
            W::Call(as_list),
            W::Call(constructor),
        ]);
        put(class, COMMAND, [W::LocalGet(2)], code);
        vec![PAYLOAD]
    };
    if !init {
        code.push(W::LocalGet(0));
    }
    Ok(locals)
}

pub(super) fn environment<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (map, source, length, index) = (1, 2, 3, 4);
    let objects = linker.classes.load(OBJECTS)?;
    let storage = linker.classes.reference_array().expect("reference arrays");
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let hash_map = linker.builtin_instance(MAP_IMPL);
    let constructor = constructor(hash_map, MAP_IMPL, VOID, linker)?;
    let insert = virtual_call(MAP_CLASS, "put", PUT, linker)?;
    field(class, ENVIRONMENT, 0, code);
    code.extend([
        W::LocalTee(map),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(hash_map),
        W::LocalTee(map),
        W::Call(constructor),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 0,
        },
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::ProcessEnvironment)),
        W::LocalTee(source),
        cast(objects),
        W::ArrayLen,
        W::LocalSet(length),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(map),
    ]);
    for offset in 0..2 {
        code.extend([
            W::LocalGet(source),
            cast(storage),
            W::LocalGet(index),
            W::I32Const(offset),
            W::I32Add,
            W::ArrayGet(storage),
            W::StructNew(string),
        ]);
    }
    code.extend([
        W::Call(insert),
        W::Drop,
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    put(class, ENVIRONMENT, [W::LocalGet(map)], code);
    code.extend([W::End, W::LocalGet(map)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

pub(super) fn directory(class: u32, set: bool, code: &mut Vec<W<'static>>) {
    if set {
        put(class, DIRECTORY, [W::LocalGet(1)], code);
        code.push(W::LocalGet(0));
    } else {
        field(class, DIRECTORY, 0, code);
    }
}

pub(super) fn start<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (
        command,
        argv,
        length,
        index,
        part,
        env,
        pairs,
        iterator,
        entry,
        message,
        handle,
        cwd,
        cause,
    ) = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13);
    let objects = linker.classes.load(OBJECTS)?;
    let strings = linker.classes.load(STRINGS)?;
    let storage = linker.classes.reference_array().expect("reference arrays");
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let to_array = virtual_call(
        LIST_CLASS,
        "toArray",
        "([Ljava/lang/Object;)[Ljava/lang/Object;",
        linker,
    )?;
    field(class, COMMAND, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 0,
        },
        W::Call(to_array),
        W::LocalTee(command),
        cast(strings),
        W::ArrayLen,
        W::LocalTee(length),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let empty = if linker.classes.target_release() == 8 {
        "0"
    } else {
        "Index 0 out of bounds for length 0"
    };
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        W::Call(super::super::concat::word(empty, linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(length),
        W::ArrayNewDefault(objects),
        W::LocalSet(argv),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(command),
        cast(storage),
        W::LocalGet(index),
        W::ArrayGet(storage),
        W::LocalSet(part),
    ]);
    nonnull(part, linker, code);
    code.extend([
        W::LocalGet(argv),
        cast(storage),
        W::LocalGet(index),
        W::LocalGet(part),
    ]);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::ArraySet(storage),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    field(class, ENVIRONMENT, 0, code);
    code.extend([
        W::LocalTee(env),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let set = Builtin::Collections(collections::Class::Set);
    let iter = Builtin::Collections(collections::Class::Iterator);
    let entry_type = Builtin::Collections(collections::Class::MapEntry);
    code.extend([
        W::LocalGet(env),
        W::Call(virtual_call(MAP_CLASS, "size", INT, linker)?),
        W::I32Const(2),
        W::I32Mul,
        W::ArrayNewDefault(objects),
        W::LocalSet(pairs),
        W::LocalGet(env),
        W::Call(virtual_call(
            MAP_CLASS,
            "entrySet",
            "()Ljava/util/Set;",
            linker,
        )?),
        W::Call(virtual_call(
            set,
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(iterator),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(virtual_call(iter, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", linker)?),
        W::LocalSet(entry),
    ]);
    for name in ["getKey", "getValue"] {
        code.extend([
            W::LocalGet(entry),
            W::Call(virtual_call(
                entry_type,
                name,
                "()Ljava/lang/Object;",
                linker,
            )?),
            W::LocalSet(part),
        ]);
        nonnull(part, linker, code);
        code.push(W::LocalGet(part));
        linker.checked_cast(string, part, code);
        code.push(W::Drop);
        code.extend([
            W::LocalGet(pairs),
            cast(storage),
            W::LocalGet(index),
            W::LocalGet(part),
        ]);
        code.extend(standard::backing(string, chars));
        code.extend([
            W::ArraySet(storage),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
        ]);
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(argv),
        cast(objects),
        W::LocalGet(pairs),
        W::RefCastNullable(ARRAY_HEAP),
    ]);
    field(class, DIRECTORY, 0, code);
    code.extend([
        W::LocalTee(cwd),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: true,
            heap_type: ARRAY_HEAP,
        }))),
        W::RefNull(ARRAY_HEAP),
        W::Else,
        W::LocalGet(cwd),
        W::Call(virtual_call(
            Builtin::File,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(cwd),
    ]);
    super::super::resource::optional_chars(cwd, string, chars, code);
    code.extend([
        W::End,
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::ProcessStartWithDirectory)),
        W::LocalSet(cause),
        W::LocalSet(message),
        W::LocalTee(handle),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(message),
        W::StructNew(string),
        W::LocalSet(message),
        W::LocalGet(cause),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::StructNew(string),
        W::LocalSet(cause),
    ]);
    let io_exception = linker.exception(Builtin::IOException);
    code.extend(exceptions::new_throwable(
        io_exception,
        W::RefNull(NULL_REF),
        W::LocalGet(cause),
        true,
    ));
    code.extend([W::LocalSet(cause), W::End]);
    code.extend(exceptions::new_throwable(
        io_exception,
        W::LocalGet(cause),
        W::LocalGet(message),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
    let child = linker.builtin_instance(Builtin::Process(Class::Child));
    let input = linker.builtin_instance(Builtin::Process(Class::Input));
    let output = linker.builtin_instance(Builtin::Process(Class::Output));
    code.extend([
        W::LocalGet(handle),
        W::LocalGet(handle),
        W::I32Const(abi::STDOUT),
        W::StructNew(input),
        W::LocalGet(handle),
        W::I32Const(abi::STDERR),
        W::StructNew(input),
        W::LocalGet(handle),
        W::StructNew(output),
        W::StructNew(child),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        HANDLE,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn constructor<R: Read + Seek>(
    class: u32,
    builtin: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .construct(
            class,
            &MethodRef {
                class: builtin.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            class,
            class,
        )?
        .expect("collection constructor"))
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn put(
    class: u32,
    member: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: member,
    });
}

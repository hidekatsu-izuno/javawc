//! Runtime.exec overloads over ProcessBuilder command and environment handling.

use super::*;
use wasm_encoder::BlockType;

use crate::wasm::bytecode::{
    collections, concat,
    documents::{cast, virtual_call},
    exceptions,
};

const COMMAND: u32 = 1;
const ENVIRONMENT: u32 = 2;
const DIRECTORY: u32 = 3;
const STRINGS: &str = "[Ljava/lang/String;";
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    from: u32,
    array: bool,
    extra: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let params = 2 + extra;
    let builder = params;
    let mut locals = vec![PAYLOAD];
    let release = linker.classes.target_release();
    let null_message = match (array, release) {
        (true, 17) => Some("Cannot read the array length because \"<parameter1>\" is null"),
        (true, 21..) => Some("Cannot read the array length because \"command\" is null"),
        (false, 17) => Some("Cannot invoke \"String.isEmpty()\" because \"<parameter1>\" is null"),
        (false, 21..) => Some("Cannot invoke \"String.isEmpty()\" because \"command\" is null"),
        _ => None,
    };
    nonnull(COMMAND, null_message, linker, code);
    let arguments = if array {
        COMMAND
    } else {
        let command = params + locals.len() as u32;
        tokenize(from, command, linker, code)?;
        locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
        command
    };

    let builtin = Builtin::Process(Class::Builder);
    let (class, init) = collections::constructor(from, builtin, "([Ljava/lang/String;)V", linker)?;
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(builder),
        W::LocalGet(arguments),
        W::Call(init),
    ]);
    if extra >= 1 {
        let first = params + locals.len() as u32;
        locals.extend(environment(class, builder, first, linker, code)?);
    }
    if extra >= 2 {
        let directory = virtual_call(
            builtin,
            "directory",
            "(Ljava/io/File;)Ljava/lang/ProcessBuilder;",
            linker,
        )?;
        code.extend([
            W::LocalGet(builder),
            W::LocalGet(DIRECTORY),
            W::Call(directory),
            W::Drop,
        ]);
    }
    let start = virtual_call(builtin, "start", PROCESS, linker)?;
    code.extend([W::LocalGet(builder), W::Call(start)]);
    Ok(locals)
}

fn tokenize<R: Read + Seek>(
    from: u32,
    command: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (tokenizer, count, index) = (command + 1, command + 2, command + 3);
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    code.extend([
        W::LocalGet(COMMAND),
        W::Call(empty),
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word("Empty command", linker)),
        code,
    );
    code.push(W::End);

    let builtin = Builtin::Collections(collections::Class::StringTokenizer);
    let (class, init) = collections::constructor(from, builtin, "(Ljava/lang/String;)V", linker)?;
    let size = virtual_call(builtin, "countTokens", INT, linker)?;
    let next = virtual_call(builtin, "nextToken", "()Ljava/lang/String;", linker)?;
    let strings = linker.classes.load(STRINGS)?;
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(tokenizer),
        W::LocalGet(COMMAND),
        W::Call(init),
        W::LocalGet(tokenizer),
        W::Call(size),
        W::LocalTee(count),
        W::ArrayNewDefault(strings),
        W::LocalSet(command),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(command),
        cast(strings),
        W::LocalGet(index),
        W::LocalGet(tokenizer),
        W::Call(next),
        W::ArraySet(strings),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn environment<R: Read + Seek>(
    class: u32,
    builder: u32,
    first: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (map, index, length, part, separator, key, value) = (
        first,
        first + 1,
        first + 2,
        first + 3,
        first + 4,
        first + 5,
        first + 6,
    );
    let strings = linker.classes.load(STRINGS)?;
    let (hash_map, init) = collections::constructor(class, MAP, VOID, linker)?;
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let index_of = virtual_call(Builtin::String, "indexOf", "(I)I", linker)?;
    let replace_first = virtual_call(
        Builtin::String,
        "replaceFirst",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let slice = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let tail = virtual_call(
        Builtin::String,
        "substring",
        "(I)Ljava/lang/String;",
        linker,
    )?;

    code.extend([
        W::LocalGet(ENVIRONMENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(hash_map),
        W::LocalTee(map),
        W::Call(init),
        W::LocalGet(ENVIRONMENT),
        cast(strings),
        W::ArrayLen,
        W::LocalSet(length),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ENVIRONMENT),
        cast(strings),
        W::LocalGet(index),
        W::ArrayGet(strings),
        W::LocalSet(part),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
    let null_message = match linker.classes.target_release() {
        17 => Some("Cannot invoke \"String.indexOf(int)\" because \"<local5>\" is null"),
        21.. => Some("Cannot invoke \"String.indexOf(int)\" because \"envstring\" is null"),
        _ => None,
    };
    nonnull(part, null_message, linker, code);
    code.extend([
        W::LocalGet(part),
        W::I32Const(0),
        W::Call(index_of),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(part),
        W::Call(concat::word("\0.*", linker)),
        W::Call(concat::word("", linker)),
        W::Call(replace_first),
        W::LocalSet(part),
        W::End,
        W::LocalGet(part),
        W::I32Const(i32::from(b'=')),
        W::Call(index_of),
        W::LocalTee(separator),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(0),
        W::LocalGet(part),
        W::I32Const(0),
        W::LocalGet(separator),
        W::Call(slice),
        W::LocalSet(key),
        W::LocalGet(part),
        W::LocalGet(separator),
        W::I32Const(1),
        W::I32Add,
        W::Call(tail),
        W::LocalSet(value),
    ]);
    for (member, prefix) in [
        (key, "Invalid environment variable name: \""),
        (value, "Invalid environment variable value: \""),
    ] {
        code.extend([
            W::LocalGet(member),
            W::I32Const(0),
            W::Call(index_of),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
            W::Call(concat::word(prefix, linker)),
            W::LocalGet(member),
            W::Call(concat::word("\"", linker)),
            W::Call(linker.concatenate_strings(3)),
            W::LocalSet(part),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(part),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(map),
        W::LocalGet(key),
        W::LocalGet(value),
        W::Call(put),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(builder),
        cast(class),
        W::LocalGet(map),
        W::StructSet {
            struct_type_index: class,
            field_index: super::builder::ENVIRONMENT,
        },
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn nonnull<R: Read + Seek>(
    local: u32,
    message: Option<&str>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    let npe = linker.exception(Builtin::NullPointerException);
    if let Some(message) = message {
        exceptions::throw_new_with_message(npe, W::Call(concat::word(message, linker)), code);
    } else {
        code.extend(exceptions::throw_new(npe));
    }
    code.push(W::End);
}

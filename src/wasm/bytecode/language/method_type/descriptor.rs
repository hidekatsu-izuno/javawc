//! Parses method descriptors with the supplied runtime class loader.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::reflection::generic::types::Class as Generic;

use super::{Builtin, Linker, PAYLOAD, Primitive, concat, exceptions};

const TEXT: u32 = 0;
const LOADER: u32 = 1;
const LENGTH: u32 = 2;
const POSITION: u32 = 3;
const TAG: u32 = 4;
const RANK: u32 = 5;
const COUNT: u32 = 6;
const RETURNING: u32 = 7;
const SEMICOLON: u32 = 8;
const PARAMETERS: u32 = 9;
const COMPONENT: u32 = 10;
const NAME: u32 = 11;
const CAUSE: u32 = 12;
const DETAIL: u32 = 13;
const RESULT: u32 = 14;
const MAX_SLOTS: i32 = 255;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let length = string_method(class, "length", "()I", linker)?;
    let char_at = string_method(class, "charAt", "(I)C", linker)?;
    let search = string_method(class, "indexOf", "(I)I", linker)?;
    let system_loader = linker.call(
        class,
        &MethodRef {
            class: "java/lang/ClassLoader".into(),
            name: "getSystemClassLoader".into(),
            descriptor: "()Ljava/lang/ClassLoader;".into(),
        },
        false,
    )?;
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    code.extend([
        W::LocalGet(LOADER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(system_loader),
        W::LocalSet(LOADER),
        W::End,
        W::LocalGet(TEXT),
        W::Call(length),
        W::LocalTee(LENGTH),
        W::I32Const(3),
        W::I32LtU,
    ]);
    fail_if(invalid, code);
    code.extend([
        W::LocalGet(TEXT),
        W::I32Const(0),
        W::Call(char_at),
        character(b'('),
        W::I32Ne,
    ]);
    fail_if(invalid, code);
    code.extend([
        W::LocalGet(TEXT),
        character(b')'),
        W::Call(search),
        W::I32Const(0),
        W::I32LtS,
    ]);
    fail_if(invalid, code);
    code.extend([
        W::LocalGet(TEXT),
        character(b'.'),
        W::Call(search),
        W::I32Const(0),
        W::I32GeS,
    ]);
    fail_if(invalid, code);

    // Store only the parameter types a valid signature can use. Continue parsing
    // longer input so later class resolution failures keep their JVM ordering.
    code.extend([
        W::LocalGet(LENGTH),
        W::I32Const(MAX_SLOTS),
        W::I32GtU,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(MAX_SLOTS),
        W::Else,
        W::LocalGet(LENGTH),
        W::End,
        W::ArrayNewDefault(array),
        W::LocalSet(PARAMETERS),
        W::I32Const(1),
        W::LocalSet(POSITION),
        W::Loop(BlockType::Empty),
    ]);
    next_character(char_at, invalid, code);
    code.extend([
        W::LocalGet(TAG),
        character(b')'),
        W::I32Eq,
        W::LocalGet(RETURNING),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(RETURNING),
    ]);
    increment(POSITION, code);
    code.extend([W::Br(1), W::End, W::I32Const(0), W::LocalSet(RANK)]);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TAG),
        character(b'['),
        W::I32Ne,
        W::BrIf(1),
    ]);
    increment(RANK, code);
    increment(POSITION, code);
    next_character(char_at, invalid, code);
    code.extend([W::Br(0), W::End, W::End]);
    increment(POSITION, code);
    code.extend([
        W::LocalGet(TAG),
        character(b'L'),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    named_component(class, invalid, linker, code)?;
    code.push(W::Else);
    primitive_component(invalid, linker, code);
    code.push(W::End);

    code.extend([W::LocalGet(RANK), W::I32Const(MAX_SLOTS), W::I32GtU]);
    fail_if(invalid, code);
    let array_class = linker.array_class();
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(RANK),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(COMPONENT),
        W::Call(array_class),
        W::LocalSet(COMPONENT),
        W::LocalGet(RANK),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(RANK),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RETURNING),
        W::If(BlockType::Empty),
        W::LocalGet(POSITION),
        W::LocalGet(LENGTH),
        W::I32Ne,
    ]);
    fail_if(invalid, code);
    code.extend([W::LocalGet(COUNT), W::I32Const(MAX_SLOTS), W::I32GtU]);
    fail_if(invalid, code);
    code.extend([
        W::LocalGet(COUNT),
        W::ArrayNewDefault(array),
        W::LocalTee(RESULT),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::I32Const(0),
        W::LocalGet(PARAMETERS),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(COMPONENT),
        W::LocalGet(RESULT),
        W::Call(linker.create_method_type()),
        W::Return,
        W::End,
        W::LocalGet(COUNT),
        W::I32Const(MAX_SLOTS),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(PARAMETERS),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(COUNT),
        W::LocalGet(COMPONENT),
        W::ArraySet(array),
        W::End,
    ]);
    increment(COUNT, code);
    code.extend([W::Br(0), W::End, W::Unreachable]);
    Ok([ValType::I32; 7].into_iter().chain([PAYLOAD; 6]).collect())
}

fn named_component<R: Read + Seek>(
    class: u32,
    invalid: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let search = string_method(class, "indexOf", "(II)I", linker)?;
    let substring = string_method(class, "substring", "(II)Ljava/lang/String;", linker)?;
    let replace = string_method(class, "replace", "(CC)Ljava/lang/String;", linker)?;
    let for_name = linker.call(
        class,
        &MethodRef {
            class: "java/lang/Class".into(),
            name: "forName".into(),
            descriptor: "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(TEXT),
        character(b';'),
        W::LocalGet(POSITION),
        W::Call(search),
        W::LocalTee(SEMICOLON),
        W::I32Const(0),
        W::I32LtS,
    ]);
    fail_if(invalid, code);
    code.extend([
        W::LocalGet(TEXT),
        W::LocalGet(POSITION),
        W::LocalGet(SEMICOLON),
        W::Call(substring),
        character(b'/'),
        character(b'.'),
        W::Call(replace),
        W::LocalSet(NAME),
        W::LocalGet(SEMICOLON),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POSITION),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(NAME),
        W::I32Const(0),
        W::LocalGet(LOADER),
        W::Call(for_name),
        W::LocalSet(COMPONENT),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let missing = linker.exception(Builtin::ClassNotFoundException);
    code.extend([
        W::LocalTee(CAUSE),
        W::RefTestNonNull(HeapType::Concrete(missing)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
        W::Call(concat::word("Type ", linker)),
        W::LocalGet(NAME),
        W::Call(concat::word(" not present", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(DETAIL),
    ]);
    let exception = linker.exception(Builtin::Generic(Generic::MissingType));
    code.extend(
        exceptions::new_throwable(exception, W::LocalGet(CAUSE), W::LocalGet(DETAIL), true)
            .into_iter()
            .take(exceptions::THROWABLE_FIELDS.len()),
    );
    code.extend([
        W::LocalGet(NAME),
        W::StructNew(exception),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

fn primitive_component<R: Read + Seek>(
    invalid: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(TAG),
        character(b'V'),
        W::I32Eq,
        W::LocalGet(RETURNING),
        W::I32Eqz,
        W::LocalGet(RANK),
        W::I32Const(0),
        W::I32Ne,
        W::I32Or,
        W::I32And,
    ]);
    fail_if(invalid, code);
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    for primitive in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
        code.extend([
            W::LocalGet(TAG),
            character(primitive.descriptor().as_bytes()[0]),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.primitive_mirror(primitive).1),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend(exceptions::throw_new(invalid));
    code.extend([W::End, W::LocalSet(COMPONENT)]);
}

fn next_character(char_at: u32, invalid: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(POSITION), W::LocalGet(LENGTH), W::I32GeU]);
    fail_if(invalid, code);
    code.extend([
        W::LocalGet(TEXT),
        W::LocalGet(POSITION),
        W::Call(char_at),
        W::LocalSet(TAG),
    ]);
}

fn increment(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(local),
    ]);
}

fn character(value: u8) -> W<'static> {
    W::I32Const(i32::from(value))
}

fn fail_if(exception: u32, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(exception));
    code.push(W::End);
}

fn string_method<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: "java/lang/String".into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(class, &method, false)?.0)
}

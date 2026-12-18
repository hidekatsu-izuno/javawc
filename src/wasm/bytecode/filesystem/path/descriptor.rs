//! Shared ownership of ordinary file-backed java.io.FileDescriptor values.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{Import, filesystem::channel as abi},
        bytecode::{
            collections,
            documents::{field, virtual_call},
            exceptions::{self, Builtin, PAYLOAD, TAG},
            link::{Linker, NULL_REF},
        },
    },
};

use super::{Class, cast, channel, random_access};

pub(in crate::wasm::bytecode) const KIND: Builtin =
    Builtin::NioPath(Class::Random(random_access::Kind::FileDescriptor));
pub(super) const CHANNEL: u32 = 0;
const PARENT: u32 = 1;
const OTHERS: u32 = 2;
const CLOSED: u32 = 3;
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const INPUT: Builtin = Builtin::NioPath(Class::FileInput);
const OUTPUT: Builtin = Builtin::NioPath(Class::FileOutput);
const RANDOM: Builtin = Builtin::NioPath(Class::Random(random_access::Kind::RandomFile));
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];

/// A guest gets one descriptor per command stream. Subsequent stream and
/// channel views share the same handle through from_descriptor.
pub(in crate::wasm::bytecode) fn standard<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    use crate::wasm::archive_runtime::filesystem::output::{READ, WRITE};
    let (number, mode) = match name {
        "in" => (0, READ),
        "out" => (1, WRITE),
        "err" => (2, WRITE),
        _ => unreachable!("standard file descriptor"),
    };
    let channel =
        linker.builtin_instance(Builtin::NioPath(Class::Channel(channel::Kind::WasiFile)));
    let descriptor = linker.builtin_instance(KIND);
    code.extend([
        W::I32Const(0),
        W::I32Const(mode),
        W::I32Const(number),
        W::Call(linker.import(Import::NioStandardChannel)),
        W::RefAsNonNull,
        W::RefNull(NULL_REF),
        W::StructNew(channel),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(descriptor),
    ]);
}

pub(super) fn make<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let descriptor = linker.builtin_instance(KIND);
    code.extend([
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(descriptor),
    ]);
}

fn set(class: u32, receiver: u32, index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

pub(super) fn attach<R: Read + Seek>(
    fd: u32,
    list: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let descriptor = linker.classes.load_builtin(KIND);
    let array_list = linker.builtin_instance(LIST);
    let init = linker
        .construct(
            descriptor,
            &MethodRef {
                class: LIST.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            array_list,
            array_list,
        )?
        .expect("ArrayList constructor for attached file streams");
    let add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    field(descriptor, PARENT, fd, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    set(descriptor, fd, PARENT, W::LocalGet(0), code);
    code.push(W::Else);
    field(descriptor, OTHERS, fd, code);
    code.extend([
        W::LocalTee(list),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(array_list),
        W::LocalTee(list),
        W::Call(init),
    ]);
    code.push(W::LocalGet(list));
    field(descriptor, PARENT, fd, code);
    code.extend([W::Call(add), W::Drop]);
    set(descriptor, fd, OTHERS, W::LocalGet(list), code);
    code.extend([
        W::End,
        W::LocalGet(list),
        W::LocalGet(0),
        W::Call(add),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

pub(super) fn close_all<R: Read + Seek>(
    fd: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let iterator = scratch;
    let primary = scratch + 1;
    let failure = scratch + 2;
    let descriptor = linker.classes.load_builtin(KIND);
    let native = linker
        .classes
        .load_builtin(Builtin::NioPath(Class::Channel(channel::Kind::WasiFile)));
    field(descriptor, CLOSED, fd, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    set(descriptor, fd, CLOSED, W::I32Const(1), code);
    let iterate = virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", "()Ljava/lang/Object;", linker)?;
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    let io = linker.classes.load_builtin(Builtin::IOException);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    field(descriptor, OTHERS, fd, code);
    code.extend([
        W::LocalTee(iterator),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(iterate),
        W::LocalSet(iterator),
    ]);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    code.extend([
        W::LocalGet(iterator),
        W::Call(next),
        W::LocalSet(failure),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    close_owner(failure, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(io)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(TAG),
        W::End,
        W::LocalGet(primary),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::LocalSet(primary),
        W::Else,
        W::LocalGet(primary),
        W::LocalGet(failure),
        W::Call(suppress),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(failure),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(failure), W::End]);
    field(descriptor, CHANNEL, fd, code);
    code.extend([
        W::LocalTee(iterator),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(native, channel::HANDLE, iterator, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(abi::CLOSE),
        W::I64Const(0),
        W::Call(linker.import(Import::NioChannelState)),
        W::Drop,
        W::End,
    ]);
    for pending in [primary, failure] {
        code.extend([
            W::LocalGet(pending),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(pending),
            W::Throw(TAG),
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn close_owner<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Empty));
    for stream in [INPUT, OUTPUT] {
        let kind = linker.classes.load_builtin(stream);
        let close = virtual_call(stream, "close", "()V", linker)?;
        code.push(W::LocalGet(owner));
        linker.type_test(kind, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(owner),
            W::Call(close),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(owner),
        W::Call(virtual_call(RANDOM, "close", "()V", linker)?),
        W::End,
    ]);
    Ok(())
}

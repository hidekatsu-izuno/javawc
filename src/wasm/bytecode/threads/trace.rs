//! Java frames for active and cooperatively suspended platform threads.

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{collections, stack_trace};

use super::*;

const HASH_MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const MAP: Builtin = Builtin::Collections(collections::Class::Map);

pub(super) fn before_suspend<R: Read + Seek>(
    thread: u32,
    globals: scheduler::Globals,
    linker: &mut Linker<R>,
) -> Result<Body> {
    let layout = linker.enable_stack_traces()?;
    let mut code = vec![
        W::GlobalGet(globals.current),
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(thread),
    ];
    layout.capture(&mut code);
    code.extend([set(thread, STACK_TRACE), W::End]);
    Ok(Body::new([PAYLOAD], code))
}

pub(super) fn dump<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::super::exceptions;
    linker.enable_stack_traces()?;
    let message = concat::word("Stack trace", linker);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::Exception),
        W::RefNull(NULL_REF),
        W::Call(message),
        false,
    ));
    code.extend([
        W::Call(linker.stack_capture(stack_trace::Capture::Fill)),
        W::Call(virtual_call(
            Builtin::Throwable,
            "printStackTrace",
            "()V",
            linker,
        )?),
    ]);
    Ok(())
}

pub(super) fn get<R: Read + Seek>(
    thread: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let trace = linker.enable_stack_traces()?;
    let current = linker.current_thread();
    linker.thread_op(Operation::TraceSnapshot);
    code.extend([
        W::LocalGet(0),
        W::Call(current),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    trace.capture(code);
    code.extend([W::Return, W::End]);
    let storage = linker.classes.reference_array().expect("reference array");
    suspended(thread, 0, trace.array, storage, [1, 2, 3], code);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn all<R: Read + Seek>(
    thread: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (map, node, candidate, entries) = (0, 1, 2, 3);
    let trace = linker.enable_stack_traces()?;
    let storage = linker.classes.reference_array().expect("reference array");
    let current_thread = linker.current_thread();
    linker.thread_op(Operation::TraceSnapshot);
    let hash = linker.builtin_instance(HASH_MAP);
    let constructor = linker
        .construct(
            thread,
            &MethodRef {
                class: HASH_MAP.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            hash,
            hash,
        )?
        .expect("HashMap constructor");
    let put = virtual_call(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    code.extend([W::Call(current_thread), W::LocalSet(candidate)]);
    platform_alive(thread, candidate, linker, code);
    code.extend([
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::LocalGet(candidate),
    ]);
    trace.capture(code);
    push_entry(storage, entries, code);
    code.push(W::End);
    scheduler::first_group_member(linker, node, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    scheduler::next_group_member(node, candidate, code);
    platform_alive(thread, candidate, linker, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(entries),
        W::LocalGet(candidate),
    ]);
    suspended(thread, candidate, trace.array, storage, [4, 5, 6], code);
    push_entry(storage, entries, code);
    code.extend([
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::StructNewDefault(hash),
        W::LocalTee(map),
        W::Call(constructor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(entries),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(map),
    ]);
    // HashMap insertion can invoke user implementations of hashCode and equals.
    let entry_field = |index| {
        [
            W::LocalGet(entries),
            W::RefCastNonNull(HeapType::Concrete(storage)),
            W::I32Const(index),
            W::ArrayGet(storage),
        ]
    };
    code.extend(entry_field(1));
    code.extend(entry_field(2));
    code.extend([W::Call(put), W::Drop]);
    code.extend(entry_field(0));
    code.extend([
        W::LocalSet(entries),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(map),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn push_entry(storage: u32, entries: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::ArrayNewFixed {
            array_type_index: storage,
            array_size: 3,
        },
        W::LocalSet(entries),
    ]);
}

fn suspended(
    thread: u32,
    owner: u32,
    array: u32,
    storage: u32,
    [trace, len, copy]: [u32; 3],
    code: &mut Vec<W<'static>>,
) {
    field(thread, STACK_TRACE, owner, code);
    code.extend([
        W::LocalTee(trace),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Else,
    ]);
    stack_trace::copy(array, storage, trace, len, copy, code);
    code.extend([W::LocalGet(copy), W::End]);
}

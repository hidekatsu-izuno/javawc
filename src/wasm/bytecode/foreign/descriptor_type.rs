//! FunctionDescriptor.toMethodType maps aggregate layouts to a single segment.
//! Descriptor construction has already excluded top-level padding layouts.
use super::*;
use crate::wasm::bytecode::{collections, language};
use wasm_encoder::HeapType;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CURRENT: u32 = 1;
    const RESULT: u32 = 2;
    const ARGS: u32 = 3;
    const COUNT: u32 = 4;
    const PARAMS: u32 = 5;
    const INDEX: u32 = 6;
    const LIST: Builtin = Builtin::Collections(collections::Class::List);

    let descriptor = l.builtin_instance(Builtin::Foreign(DescriptorImpl));
    let array = l.classes.load("[Ljava/lang/Class;")?;
    let segment = l.classes.load_builtin(Builtin::Foreign(Segment));
    let segment_class = l.class_mirror(segment).1;
    let aggregates = [StructImpl, UnionImpl, SequenceImpl]
        .map(|layout| l.builtin_instance(Builtin::Foreign(layout)));
    let carrier = virtual_call(Builtin::Foreign(Value), "carrier", "()Ljava/lang/Class;", l)?;
    let emit_carrier = |c: &mut Vec<W<'static>>| {
        for (i, ty) in aggregates.into_iter().enumerate() {
            c.extend([
                W::LocalGet(CURRENT),
                W::RefTestNonNull(HeapType::Concrete(ty)),
            ]);
            if i > 0 {
                c.push(W::I32Or);
            }
        }
        c.extend([
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(segment_class),
            W::Else,
            W::LocalGet(CURRENT),
            W::Call(carrier),
            W::End,
        ]);
    };

    field(descriptor, 0, 0, c);
    c.extend([
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(l.primitive_mirror(Primitive::Void).1),
        W::Else,
    ]);
    emit_carrier(c);
    c.extend([W::End, W::LocalSet(RESULT)]);

    field(descriptor, 1, 0, c);
    c.extend([
        W::LocalTee(ARGS),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::LocalTee(COUNT),
        W::ArrayNewDefault(array),
        W::LocalSet(PARAMS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ARGS),
        W::LocalGet(INDEX),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::LocalSet(CURRENT),
        W::LocalGet(PARAMS),
        cast(array),
        W::LocalGet(INDEX),
    ]);
    emit_carrier(c);
    c.extend([
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
        W::LocalGet(PARAMS),
        // Delegate slot limits and type interning to MethodType itself.
        W::Call(static_call(
            class,
            Builtin::Language(language::Class::MethodType),
            "methodType",
            "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            l,
        )?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

//! Per-stream ObjectInputFilter checks for graph reads.
use super::*;
use serialization::Class as Serial;

const STATUS: Builtin = Builtin::Serialization(Serial::FilterStatus);

// Superclass descriptors enter a new level, including the null terminator.
// References are cumulative even when the graph read throws.
pub(super) fn wrapped<R: Read + Seek>(stream: u32, parent: bool, linker: &mut Linker<R>) -> Body {
    let mut code = Vec::new();
    let result = if parent { 1 } else { 2 };
    for member in [REFERENCES, DEPTH] {
        increment(stream, member, 1, &mut code);
    }
    exceptions::open_catch(&mut code);
    code.push(W::LocalGet(0));
    if !parent {
        code.push(W::LocalGet(1));
    }
    code.extend([
        W::Call(linker.object_graph(if parent {
            Helper::Descriptor
        } else {
            Helper::ReadBody
        })),
        W::LocalSet(result),
    ]);
    increment(stream, DEPTH, -1, &mut code);
    code.extend([W::LocalGet(result), W::Return]);
    exceptions::close_catch(&mut code);
    code.push(W::LocalSet(result));
    increment(stream, DEPTH, -1, &mut code);
    code.extend([W::LocalGet(result), W::Throw(exceptions::TAG), W::End]);
    Body::new([PAYLOAD], code)
}

fn increment(stream: u32, member: u32, delta: i64, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(stream)]);
    field(stream, member, 0, code);
    code.extend([
        W::I64Const(delta),
        W::I64Add,
        W::StructSet {
            struct_type_index: stream,
            field_index: member,
        },
    ]);
}

pub(super) fn reference<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    if linker.classes.target_release() >= 9 {
        code.extend([
            W::LocalGet(0),
            null(),
            W::I32Const(-1),
            W::Call(linker.object_graph(Helper::Check)),
        ]);
    }
}

pub(super) fn check<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.classes.load_builtin(Builtin::Class);
    let values = linker.builtin_instance(Builtin::Serialization(Serial::FilterValues));
    let block = linker.builtin_instance(BLOCK);
    let status = linker.classes.load_builtin(STATUS);
    let runtime = linker.exception(Builtin::RuntimeException);
    let (result, cause) = (3, 4);
    let mut code = vec![];
    field(stream, FILTER, 0, &mut code);
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::Call(linker.initialize(status)),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(&mut code);
    field(stream, FILTER, 0, &mut code);
    code.extend([W::LocalGet(1), W::LocalGet(2), W::I64ExtendI32S]);
    for member in [DEPTH, REFERENCES] {
        field(stream, member, 0, &mut code);
    }
    field(stream, FRAMING, 0, &mut code);
    code.extend([
        cast(block),
        W::StructGet {
            struct_type_index: block,
            field_index: block::BYTES,
        },
        W::StructNew(values),
        W::Call(virtual_call(
            Builtin::Serialization(Serial::Filter),
            "checkInput",
            "(Ljava/io/ObjectInputFilter$FilterInfo;)Ljava/io/ObjectInputFilter$Status;",
            linker,
        )?),
        W::LocalSet(result),
        W::Br(2),
    ]);
    exceptions::close_catch(&mut code);
    code.extend([
        W::LocalTee(cause),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(exceptions::TAG),
        W::End,
        W::GlobalGet(linker.object_constant(STATUS, "REJECTED").index),
        W::LocalSet(result),
        W::End,
    ]);
    for (test, message) in [
        (W::RefIsNull, "filter status: null"),
        (W::RefEq, "filter status: REJECTED"),
    ] {
        code.push(W::LocalGet(result));
        if matches!(test, W::RefEq) {
            code.push(W::GlobalGet(
                linker.object_constant(STATUS, "REJECTED").index,
            ));
        }
        code.extend([test, W::If(BlockType::Empty)]);
        code.extend(exceptions::new_throwable(
            linker.exception(INVALID_CLASS),
            W::LocalGet(cause),
            W::Call(concat::word(message, linker)),
            true,
        ));
        code.extend([W::Throw(exceptions::TAG), W::End]);
    }
    code.push(W::End);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(class), Value::Int],
            result: None,
        },
        Body::new([PAYLOAD, PAYLOAD], code),
    ))
}

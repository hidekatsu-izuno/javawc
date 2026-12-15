//! Materialize segment descriptions only on the exceptional path or toString.
use super::*;
use crate::wasm::bytecode::{concat::word, exceptions};

pub(super) fn reject_message<R: Read + Seek>(
    kind: Builtin,
    text: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(kind), W::Call(word(text, l)), c);
    c.push(W::End);
}

pub(super) fn segment_text<R: Read + Seek>(
    heap: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        l,
    )?;
    native(heap, 0, l, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("MemorySegment{ kind: native", l)),
        W::Else,
        W::Call(word("MemorySegment{ kind: heap, heapBase: ", l)),
    ]);
    field(heap, 0, 0, c);
    c.extend([
        W::Call(static_call(
            heap,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::Call(concat),
        W::End,
        W::Call(word(", address: 0x", l)),
        W::Call(concat),
    ]);
    address(heap, 0, c);
    c.extend([
        W::Call(static_call(
            heap,
            Builtin::Wrapper(Primitive::Long),
            "toHexString",
            "(J)Ljava/lang/String;",
            l,
        )?),
        W::Call(concat),
        W::Call(word(", byteSize: ", l)),
        W::Call(concat),
    ]);
    field(heap, SIZE, 0, c);
    c.extend([
        W::Call(static_call(
            heap,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(concat),
        W::Call(word(" }", l)),
        W::Call(concat),
    ]);
    Ok(())
}

pub(super) enum Error {
    InvalidAlignment,
    Size(i64),
    Bounds(i64),
    Alignment(u32),
}

// The caller leaves the failure predicate on the stack and supplies a scratch
// reference local for the final message.
pub(super) fn reject_layout<R: Read + Seek>(
    error: Error,
    heap: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        l,
    )?;
    let number = static_call(
        heap,
        Builtin::Wrapper(Primitive::Long),
        "toString",
        "(J)Ljava/lang/String;",
        l,
    )?;
    c.push(W::If(BlockType::Empty));
    let kind = match error {
        Error::InvalidAlignment => {
            c.extend([
                W::Call(word("Invalid alignment: ", l)),
                W::LocalGet(1),
                W::Call(number),
                W::Call(concat),
            ]);
            Builtin::IllegalArgumentException
        }
        Error::Size(width) => {
            c.push(W::Call(word(
                &format!("Segment size is not a multiple of {width}. Size: "),
                l,
            )));
            field(heap, SIZE, 0, c);
            c.extend([W::I64ExtendI32U, W::Call(number), W::Call(concat)]);
            Builtin::IllegalStateException
        }
        Error::Bounds(width) => {
            c.extend([
                W::Call(word("Out of bound access on segment ", l)),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Foreign(Segment),
                    "toString",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::Call(concat),
                W::Call(word("; new offset = ", l)),
                W::Call(concat),
                W::LocalGet(2),
                W::Call(number),
                W::Call(concat),
                W::Call(word(&format!("; new length = {width}"), l)),
                W::Call(concat),
            ]);
            Builtin::IndexOutOfBoundsException
        }
        Error::Alignment(layout) => {
            c.extend([
                W::Call(word("Target offset ", l)),
                W::LocalGet(2),
                W::Call(number),
                W::Call(concat),
                W::Call(word(" is incompatible with alignment constraint ", l)),
                W::Call(concat),
            ]);
            field(layout, 0, 1, c);
            c.extend([
                W::Call(number),
                W::Call(concat),
                W::Call(word(" (of ", l)),
                W::Call(concat),
            ]);
            // Value access uses the unnamed layout, retaining order and alignment.
            field(layout, 0, 1, c);
            field(layout, 1, 1, c);
            c.extend([
                W::RefNull(NULL_REF),
                W::StructNew(layout),
                W::Call(virtual_call(
                    Builtin::Foreign(Layout),
                    "toString",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::Call(concat),
                W::Call(word(") for segment ", l)),
                W::Call(concat),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Foreign(Segment),
                    "toString",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::Call(concat),
            ]);
            Builtin::IllegalArgumentException
        }
    };
    c.push(W::LocalSet(temp));
    exceptions::throw_new_with_message(l.exception(kind), W::LocalGet(temp), c);
    c.push(W::End);
    Ok(())
}

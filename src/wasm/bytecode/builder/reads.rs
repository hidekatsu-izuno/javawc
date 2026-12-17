//! Mutable sequences have a logical end independent of the backing array size.
use super::*;
use crate::wasm::bytecode::{
    instant::static_call,
    standard::string_ranges::{throw_index_message, throw_indices, throw_null_destination},
};

pub(super) fn point<R: Read + Seek>(
    b: Layout,
    string: u32,
    before: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (length, previous) = (2, 3);
    let mut locals = vec![ValType::I32];
    if before {
        locals.push(ValType::I32);
        c.extend([
            W::LocalGet(1),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(previous),
        ]);
        if l.classes.target_release() >= 21 {
            mutations::require_index(b, string, previous, length, l, c);
        } else {
            c.push(W::LocalGet(previous));
            b.receiver(c);
            c.extend([b.get(LENGTH), W::I32GeU, W::If(BlockType::Empty)]);
            throw_indices(
                [string, b.chars],
                &[("String index out of range: ", 1)],
                l,
                c,
            );
            c.push(W::End);
        }
    } else {
        mutations::require_index(b, string, 1, length, l, c);
    }
    b.receiver(c);
    c.extend([b.get(VALUE), W::LocalGet(1)]);
    let name = if before {
        c.push(W::I32Const(0));
        "codePointBefore"
    } else {
        c.push(W::LocalGet(length));
        "codePointAt"
    };
    c.push(W::Call(static_call(
        b.class,
        Builtin::Wrapper(Primitive::Char),
        name,
        "([CII)I",
        l,
    )?));
    Ok(locals)
}

pub(super) fn range<R: Read + Seek>(
    method: Method,
    b: Layout,
    string: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let copy = matches!(method, Method::GetChars);
    let length = if copy { 5 } else { 3 };
    let release = l.classes.target_release();
    let layout = [string, b.chars];
    b.receiver(c);
    c.extend([b.get(LENGTH), W::LocalSet(length)]);
    let character = Builtin::Wrapper(Primitive::Char);
    if matches!(method, Method::OffsetByCodePoints) {
        b.receiver(c);
        c.extend([
            b.get(VALUE),
            W::I32Const(0),
            W::LocalGet(length),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(static_call(
                b.class,
                character,
                "offsetByCodePoints",
                "([CIIII)I",
                l,
            )?),
        ]);
        return Ok(vec![ValType::I32]);
    }
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(2),
        W::LocalGet(length),
        W::I32GtS,
        W::I32Or,
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let bounds = Builtin::IndexOutOfBoundsException;
    let string_bounds = Builtin::StringIndexOutOfBoundsException;
    if !copy && release < 21 {
        c.extend(exceptions::throw_new(l.exception(bounds)));
    } else if release == 8 {
        c.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        throw_indices(layout, &[("String index out of range: ", 1)], l, c);
        c.extend([
            W::End,
            W::LocalGet(2),
            W::LocalGet(length),
            W::I32GtS,
            W::If(BlockType::Empty),
        ]);
        throw_indices(layout, &[("String index out of range: ", 2)], l, c);
        c.push(W::End);
        exceptions::throw_new_with_message(
            l.exception(string_bounds),
            W::Call(concat::word("srcBegin > srcEnd", l)),
            c,
        );
    } else {
        let exception = if copy { string_bounds } else { bounds };
        throw_index_message(exception, layout, &range_parts(1, 2, length, release), l, c);
    }
    c.push(W::End);
    b.receiver(c);
    c.push(b.get(VALUE));
    if !copy {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(1),
            W::I32Sub,
            W::Call(static_call(
                b.class,
                character,
                "codePointCount",
                "([CII)I",
                l,
            )?),
        ]);
        return Ok(vec![ValType::I32]);
    }
    let (source, count, dst_len, dst_end) = (6, 7, 8, 9);
    c.extend([
        W::LocalSet(source),
        W::LocalGet(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw_null_destination(l, c);
    // Check the source first. Use subtraction for bounds even when the end
    // index in the Java diagnostic wraps around to a negative int.
    c.extend([
        W::End,
        W::LocalGet(3),
        b.cast_chars(),
        W::ArrayLen,
        W::LocalSet(dst_len),
        W::LocalGet(2),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalSet(count),
        W::LocalGet(4),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(4),
        W::LocalGet(dst_len),
        W::LocalGet(count),
        W::I32Sub,
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    if release == 8 {
        c.extend(exceptions::throw_new(
            l.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
    } else {
        c.extend([
            W::LocalGet(4),
            W::LocalGet(count),
            W::I32Add,
            W::LocalSet(dst_end),
        ]);
        throw_index_message(
            bounds,
            layout,
            &range_parts(4, dst_end, dst_len, release),
            l,
            c,
        );
    }
    c.push(W::End);
    b.copy_range(3, W::LocalGet(4), source, W::LocalGet(1), count, c);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn range_parts(start: u32, end: u32, length: u32, release: u16) -> [(&'static str, u32); 3] {
    if release >= 21 {
        [
            ("Range [", start),
            (", ", end),
            (") out of bounds for length ", length),
        ]
    } else {
        [("start ", start), (", end ", end), (", length ", length)]
    }
}

pub(super) fn slice_error<R: Read + Seek>(
    layout: [u32; 2],
    end: u32,
    length: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    if release == 8 {
        // A negative start takes precedence over an excessive end. For a
        // reversed range the diagnostic uses the signed Java int difference.
        code.extend([
            W::LocalGet(1),
            W::LocalGet(end),
            W::LocalGet(end),
            W::LocalGet(1),
            W::I32Sub,
            W::LocalGet(end),
            W::LocalGet(length),
            W::I32GtS,
            W::Select,
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::Select,
            W::LocalSet(index),
        ]);
        throw_indices(
            layout,
            &[("String index out of range: ", index)],
            linker,
            code,
        );
    } else {
        throw_indices(layout, &range_parts(1, end, length, release), linker, code);
    }
}

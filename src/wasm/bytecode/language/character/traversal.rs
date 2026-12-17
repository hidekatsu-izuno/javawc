//! Code-point traversal over UTF-16 arrays and arbitrary CharSequence implementations.
use super::super::{Class, code_point_range};
use super::*;
use crate::wasm::bytecode::documents::nonnull;

#[derive(Clone, Copy)]
enum Input {
    Array(u32),
    Sequence { length: u32, at: u32 },
}

impl Input {
    fn new<R: Read + Seek>(array: bool, l: &mut Linker<R>) -> Result<Self> {
        if array {
            return Ok(Self::Array(l.classes.load("[C")?));
        }
        let seq = Builtin::Language(Class::CharSequence);
        Ok(Self::Sequence {
            length: virtual_call(seq, "length", "()I", l)?,
            at: virtual_call(seq, "charAt", "(I)C", l)?,
        })
    }

    fn length(self, c: &mut Vec<W<'static>>) {
        c.push(W::LocalGet(0));
        match self {
            Self::Sequence { length, .. } => c.push(W::Call(length)),
            Self::Array(ty) => c.extend([W::RefCastNonNull(HeapType::Concrete(ty)), W::ArrayLen]),
        }
    }

    fn read(self, index: u32, delta: i32, unit: u32, c: &mut Vec<W<'static>>) {
        c.push(W::LocalGet(0));
        if let Self::Array(ty) = self {
            c.push(W::RefCastNonNull(HeapType::Concrete(ty)));
        }
        c.push(W::LocalGet(index));
        if delta != 0 {
            c.extend([W::I32Const(delta), W::I32Add]);
        }
        c.push(match self {
            Self::Array(ty) => W::ArrayGetU(ty),
            Self::Sequence { at, .. } => W::Call(at),
        });
        c.push(W::LocalSet(unit));
    }
}

fn bounds<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IndexOutOfBoundsException),
    ));
    c.push(W::End);
}

pub(in crate::wasm::bytecode::language) fn point<R: Read + Seek>(
    array: bool,
    before: bool,
    limited: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = Input::new(array, l)?;
    let (index, start, length, unit, other) = (1, 2, 3, 4, 5);
    if limited {
        c.extend([
            W::LocalGet(index),
            W::LocalGet(start),
            W::I32LeS,
            W::LocalGet(start),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
        ]);
        bounds(l, c);
    }
    nonnull(0, l, c);
    if before {
        c.extend([
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(index),
        ]);
    }
    if let Input::Array(chars) = input {
        input.length(c);
        c.push(W::LocalSet(length));
        if limited {
            c.extend([W::LocalGet(index), W::LocalGet(length), W::I32GeU]);
            bounds(l, c);
            array_index(0, chars, index, c);
        } else {
            let string = l.runtime_string();
            indexed_array([0, index, length], [string, chars], l, c);
        }
        c.extend([W::ArrayGetU(chars), W::LocalSet(unit)]);
    } else {
        input.read(index, 0, unit, c);
    }
    let (first, second) = if before {
        (0xdc00, 0xd800)
    } else {
        (0xd800, 0xdc00)
    };
    code_point_range(unit, first, first + 0x3ff, c);
    c.extend([W::If(BlockType::Empty), W::LocalGet(index)]);
    if before {
        c.extend([W::LocalGet(start), W::I32GtS]);
    } else {
        c.extend([W::I32Const(1), W::I32Add]);
        input.length(c);
        c.push(W::I32LtS);
    }
    c.push(W::If(BlockType::Empty));
    input.read(index, if before { -1 } else { 1 }, other, c);
    code_point_range(other, second, second + 0x3ff, c);
    c.push(W::If(BlockType::Empty));
    if before {
        combine_surrogates(other, unit, c);
    } else {
        combine_surrogates(unit, other, c);
    }
    c.extend([W::Return, W::End, W::End, W::End, W::LocalGet(unit)]);
    Ok(vec![ValType::I32; if limited { 3 } else { 4 }])
}

pub(in crate::wasm::bytecode::language) fn walk<R: Read + Seek>(
    array: bool,
    count: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = Input::new(array, l)?;
    let (start, end, index, remaining, unit) = if array {
        (1, 2, 3, 4, 5)
    } else {
        (3, 4, 1, 2, 5)
    };
    nonnull(0, l, c);
    input.length(c);
    if array {
        c.extend([
            W::LocalTee(unit),
            W::LocalGet(start),
            W::I32LtU,
            W::LocalGet(unit),
            W::LocalGet(start),
            W::I32Sub,
            W::LocalGet(end),
            W::I32LtU,
            W::I32Or,
        ]);
        bounds(l, c);
        c.extend([
            W::LocalGet(start),
            W::LocalGet(end),
            W::I32Add,
            W::LocalSet(end),
        ]);
    } else if count {
        c.extend([W::LocalGet(2), W::I32LtU]);
        bounds(l, c);
        c.extend([
            W::LocalGet(2),
            W::LocalSet(end),
            W::I32Const(0),
            W::LocalSet(remaining),
        ]);
    } else {
        c.push(W::LocalSet(end));
    }
    c.extend([
        W::LocalGet(index),
        W::LocalGet(start),
        W::I32LtS,
        W::LocalGet(index),
        W::LocalGet(end),
        W::I32GtS,
        W::I32Or,
    ]);
    bounds(l, c);
    if count {
        step(input, true, true, start, end, index, remaining, unit, l, c);
    } else {
        c.extend([
            W::LocalGet(remaining),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
        ]);
        step(input, true, false, start, end, index, remaining, unit, l, c);
        c.push(W::Else);
        step(
            input, false, false, start, end, index, remaining, unit, l, c,
        );
        c.push(W::End);
    }
    c.push(W::LocalGet(if count { remaining } else { index }));
    Ok(vec![ValType::I32; if array { 1 } else { 3 }])
}

fn step<R: Read + Seek>(
    input: Input,
    forward: bool,
    count: bool,
    start: u32,
    end: u32,
    index: u32,
    remaining: u32,
    unit: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let delta = if forward { 1 } else { -1 };
    let limit = if forward { end } else { start };
    let (first, second) = if forward {
        (0xd800, 0xdc00)
    } else {
        (0xdc00, 0xd800)
    };
    c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    if !count {
        c.extend([W::LocalGet(remaining), W::I32Eqz, W::BrIf(1)]);
    }
    c.extend([W::LocalGet(index), W::LocalGet(limit), W::I32Eq]);
    if count {
        c.push(W::BrIf(1));
    } else {
        bounds(l, c);
    }
    input.read(index, if forward { 0 } else { -1 }, unit, c);
    c.extend([
        W::LocalGet(index),
        W::I32Const(delta),
        W::I32Add,
        W::LocalSet(index),
    ]);
    code_point_range(unit, first, first + 0x3ff, c);
    c.extend([
        W::LocalGet(index),
        W::LocalGet(limit),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    input.read(index, if forward { 0 } else { -1 }, unit, c);
    code_point_range(unit, second, second + 0x3ff, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(index),
        W::I32Const(delta),
        W::I32Add,
        W::LocalSet(index),
        W::End,
        W::End,
        W::LocalGet(remaining),
        W::I32Const(if count { 1 } else { -delta }),
        W::I32Add,
        W::LocalSet(remaining),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
